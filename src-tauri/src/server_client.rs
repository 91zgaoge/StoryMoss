//! StoryMoss Server HTTP 客户端（订阅权威源 + 桌面 OAuth 中转）
//!
//! v0.99.32: 日志上传改为「直连优先 + 系统代理兜底」——reqwest 默认
//! `auto_sys_proxy` 会走 macOS 系统代理，系统代理节点故障时上传会悬挂
//! 50–82s 后失败（真机 2026-12-03 07:42/07:44）；直连官网一直可用。

use std::{error::Error as StdError, time::Duration};

use reqwest::Client;
use serde::Deserialize;

use crate::error::AppError;

const DEFAULT_BASE_URL: &str = "https://storymoss.top";
/// 建连上限：系统代理/远端节点故障时不让请求无限悬挂
const SERVER_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
/// 单次请求总上限（含上传 body 写入）
const SERVER_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Deserialize)]
pub struct RemoteSubscription {
    pub tier: String,
    pub status: String,
    #[serde(default)]
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DesktopLogin {
    pub token: String,
    pub user_id: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct PollResponse {
    token: String,
    user: PollUser,
}

#[derive(Deserialize)]
struct PollUser {
    id: String,
    email: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

pub struct ServerClient {
    base_url: String,
    /// 系统代理客户端（受限网络下访问官网）
    client: Client,
    /// 直连客户端（忽略系统代理与环境变量代理）
    direct_client: Client,
}

fn build_server_client(no_proxy: bool) -> Client {
    let mut builder = Client::builder()
        .connect_timeout(SERVER_CONNECT_TIMEOUT)
        .timeout(SERVER_REQUEST_TIMEOUT);
    if no_proxy {
        builder = builder.no_proxy();
    }
    builder.build().unwrap_or_else(|_| Client::new())
}

/// 上传尝试路线：直连优先（官网/镜像可直达），系统代理兜底（受限网络）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UploadRoute {
    Direct,
    SystemProxy,
}

impl UploadRoute {
    fn label(self) -> &'static str {
        match self {
            UploadRoute::Direct => "直连",
            UploadRoute::SystemProxy => "系统代理",
        }
    }
}

const UPLOAD_ROUTES: [UploadRoute; 2] = [UploadRoute::Direct, UploadRoute::SystemProxy];

/// 单条路线的上传结果，用于判定是否换路重试。
enum UploadOutcome {
    Ok { accepted: bool, duplicate: bool },
    Transport(String),
    ServerStatus { status: u16, body: String },
    Local(String),
}

impl UploadOutcome {
    fn summary(&self) -> String {
        match self {
            UploadOutcome::Transport(msg) => format!("传输失败: {msg}"),
            UploadOutcome::ServerStatus { status, body } => {
                format!("HTTP {status}: {}", truncate_body(body))
            }
            UploadOutcome::Ok { .. } => "成功".to_string(),
            UploadOutcome::Local(msg) => msg.clone(),
        }
    }
}

/// 换路重试策略（纯函数）：传输层错误与 5xx 重试；409 幂等重复、
/// 401/其它 4xx 是确定性结果，换路也不会改变，直接返回。
fn upload_should_try_fallback(outcome: &UploadOutcome) -> bool {
    match outcome {
        UploadOutcome::Transport(_) => true,
        UploadOutcome::ServerStatus { status, .. } => (500..=599).contains(status),
        UploadOutcome::Ok { .. } | UploadOutcome::Local(_) => false,
    }
}

fn upload_outcome_result(
    outcome: UploadOutcome,
    failures: &[String],
) -> Result<(bool, bool), AppError> {
    match outcome {
        UploadOutcome::Ok {
            accepted,
            duplicate,
        } => Ok((accepted, duplicate)),
        UploadOutcome::Local(msg) => Err(AppError::internal(msg)),
        UploadOutcome::Transport(msg) => Err(AppError::internal(join_failures(
            format!("上传日志包失败: {msg}"),
            failures,
        ))),
        UploadOutcome::ServerStatus { status, body } => match status {
            401 => Err(AppError::validation_failed(
                "服务端尚未开启免登录上传，请更新服务端或登录账号后重试",
                None::<String>,
            )),
            s => Err(AppError::internal(join_failures(
                format!("日志上传失败（HTTP {s}）: {}", truncate_body(&body)),
                failures,
            ))),
        },
    }
}

/// 失败信息带上前序路线的尝试原因，便于日志区分「直连失败」与
/// 「代理兜底也失败」。
fn join_failures(message: String, failures: &[String]) -> String {
    if failures.is_empty() {
        return message;
    }
    format!("{message}（此前尝试：{}）", failures.join("；"))
}

fn truncate_body(body: &str) -> &str {
    &body[..body.floor_char_boundary(body.len().min(200))]
}

/// reqwest Display 只给顶层 "error sending request..."；把 source chain
/// 拼进来才能区分代理 CONNECT 失败、TLS 失败还是超时。
fn error_chain(err: &reqwest::Error) -> String {
    let mut out = err.to_string();
    let mut source = StdError::source(err);
    while let Some(inner) = source {
        out.push_str(" <- ");
        out.push_str(&inner.to_string());
        source = StdError::source(inner);
    }
    out
}

impl ServerClient {
    pub fn new() -> Self {
        let base_url =
            std::env::var("STORYMOSS_SERVER_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client: build_server_client(false),
            direct_client: build_server_client(true),
        }
    }

    pub fn desktop_auth_url(&self, provider: &str, dstate: &str, invite: Option<&str>) -> String {
        let mut url = format!(
            "{}/api/auth/{}/start?client=desktop&dstate={}",
            self.base_url, provider, dstate
        );
        if let Some(code) = invite.filter(|c| !c.trim().is_empty()) {
            url.push_str(&format!("&invite={}", urlencoding::encode(code.trim())));
        }
        url
    }

    /// Ok(None) = pending；Err = 过期或网络失败；403 + `{"error": code}` =
    /// 登录失败 （以 `AUTH_FAILED:<code>` 前缀上抛，前端按 code
    /// 映射文案并终止轮询）
    pub async fn desktop_poll(&self, dstate: &str) -> Result<Option<DesktopLogin>, AppError> {
        let resp = self
            .client
            .get(format!("{}/api/auth/desktop-poll", self.base_url))
            .query(&[("dstate", dstate)])
            .send()
            .await
            .map_err(|e| format!("desktop poll failed: {}", e))?;
        match resp.status().as_u16() {
            202 => Ok(None),
            200 => {
                let body: PollResponse = resp
                    .json()
                    .await
                    .map_err(|e| format!("bad poll body: {}", e))?;
                Ok(Some(DesktopLogin {
                    token: body.token,
                    user_id: body.user.id,
                    email: body.user.email,
                    display_name: body.user.display_name,
                    avatar_url: body.user.avatar_url,
                }))
            }
            403 => {
                let code = resp
                    .json::<serde_json::Value>()
                    .await
                    .ok()
                    .and_then(|v| {
                        v.get("error")
                            .and_then(|e| e.as_str())
                            .map(|s| s.to_string())
                    })
                    .unwrap_or_else(|| "unknown".to_string());
                Err(format!("AUTH_FAILED:{}", code).into())
            }
            s => Err(format!("desktop poll status {}", s).into()),
        }
    }

    pub async fn get_subscription(&self, token: &str) -> Result<RemoteSubscription, AppError> {
        let resp = self
            .client
            .get(format!("{}/api/subscription/me", self.base_url))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| format!("get subscription failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("subscription status {}", resp.status()).into());
        }
        resp.json()
            .await
            .map_err(|e| format!("bad subscription body: {}", e).into())
    }

    pub async fn dev_upgrade(
        &self,
        token: &str,
        tier: &str,
    ) -> Result<RemoteSubscription, AppError> {
        let resp = self
            .client
            .post(format!("{}/api/subscription/dev-upgrade", self.base_url))
            .bearer_auth(token)
            .json(&serde_json::json!({"tier": tier}))
            .send()
            .await
            .map_err(|e| format!("dev upgrade failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("dev upgrade status {}", resp.status()).into());
        }
        resp.json()
            .await
            .map_err(|e| format!("bad upgrade body: {}", e).into())
    }

    /// v0.89.0: 上传日志压缩包（multipart）。返回 (accepted, duplicate)——
    /// 服务端对同 sha256 幂等返回 409，视为 duplicate=true 不算错误。
    /// v0.93.3: `token` 可空——None 匿名上传（不带 Authorization 头）。
    /// v0.99.32: 直连优先 + 系统代理兜底；每次尝试都有建连/请求上限，
    /// 失败信息带完整原因链（代理 CONNECT/TLS/超时可区分）。
    pub async fn upload_log_package(
        &self,
        token: Option<&str>,
        bytes: Vec<u8>,
        filename: &str,
        sha256: &str,
    ) -> Result<(bool, bool), AppError> {
        let mut failures: Vec<String> = Vec::new();
        for idx in 0..UPLOAD_ROUTES.len() {
            let route = UPLOAD_ROUTES[idx];
            let client = match route {
                UploadRoute::Direct => &self.direct_client,
                UploadRoute::SystemProxy => &self.client,
            };
            let outcome = self
                .upload_once(client, token, &bytes, filename, sha256)
                .await;
            let has_next = idx + 1 < UPLOAD_ROUTES.len();
            if has_next && upload_should_try_fallback(&outcome) {
                log::warn!(
                    "[ServerClient] 日志上传{}失败（{}），换路重试：{}",
                    route.label(),
                    outcome.summary(),
                    UPLOAD_ROUTES[idx + 1].label()
                );
                failures.push(format!("{}: {}", route.label(), outcome.summary()));
                continue;
            }
            return upload_outcome_result(outcome, &failures);
        }
        // 所有路线均已尝试（循环内必 return），保留兜底不 panic
        Err(AppError::internal(
            "上传日志包失败: 没有可用上传路线".to_string(),
        ))
    }

    /// 单条路线的上传尝试（不重试），仅收集结果
    async fn upload_once(
        &self,
        client: &Client,
        token: Option<&str>,
        bytes: &[u8],
        filename: &str,
        sha256: &str,
    ) -> UploadOutcome {
        let part = match reqwest::multipart::Part::bytes(bytes.to_vec())
            .file_name(filename.to_string())
            .mime_str("application/zip")
        {
            Ok(part) => part,
            Err(e) => return UploadOutcome::Local(format!("mime: {e}")),
        };
        let form = reqwest::multipart::Form::new()
            .text("sha256", sha256.to_string())
            .part("file", part);
        let mut req = client
            .post(format!("{}/api/logs/upload", self.base_url))
            .multipart(form);
        if let Some(token) = token {
            req = req.bearer_auth(token);
        }
        match req.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                match status {
                    200 | 201 => UploadOutcome::Ok {
                        accepted: true,
                        duplicate: false,
                    },
                    409 => UploadOutcome::Ok {
                        accepted: false,
                        duplicate: true,
                    },
                    _ => UploadOutcome::ServerStatus {
                        status,
                        body: resp.text().await.unwrap_or_default(),
                    },
                }
            }
            Err(e) => UploadOutcome::Transport(error_chain(&e)),
        }
    }

    pub async fn logout(&self, token: &str) -> Result<(), AppError> {
        let _ = self
            .client
            .post(format!("{}/api/auth/logout", self.base_url))
            .bearer_auth(token)
            .send()
            .await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_auth_url_format() {
        let c = ServerClient::new();
        assert_eq!(
            c.desktop_auth_url("google", "abc", None),
            "https://storymoss.top/api/auth/google/start?client=desktop&dstate=abc"
        );
        assert_eq!(
            c.desktop_auth_url("google", "abc", Some("BETA 1")),
            "https://storymoss.top/api/auth/google/start?client=desktop&dstate=abc&invite=BETA%201"
        );
    }

    #[test]
    fn remote_subscription_parses_server_json() {
        let s: RemoteSubscription = serde_json::from_str(
            r#"{"user_id":"u","tier":"pro","status":"active","expires_at":null}"#,
        )
        .unwrap();
        assert_eq!(s.tier, "pro");
        assert_eq!(s.expires_at, None);
    }

    #[test]
    fn upload_routes_prefer_direct_then_system_proxy() {
        assert_eq!(
            UPLOAD_ROUTES,
            [UploadRoute::Direct, UploadRoute::SystemProxy]
        );
    }

    #[test]
    fn upload_retries_only_transport_and_server_errors() {
        assert!(upload_should_try_fallback(&UploadOutcome::Transport(
            "proxy connect timeout".into()
        )));
        for status in [500u16, 502, 503, 599] {
            assert!(upload_should_try_fallback(&UploadOutcome::ServerStatus {
                status,
                body: String::new(),
            }));
        }
        for status in [200u16, 201, 400, 401, 403, 409, 499] {
            assert!(!upload_should_try_fallback(&UploadOutcome::ServerStatus {
                status,
                body: String::new(),
            }));
        }
        assert!(!upload_should_try_fallback(&UploadOutcome::Ok {
            accepted: true,
            duplicate: false,
        }));
        assert!(!upload_should_try_fallback(&UploadOutcome::Ok {
            accepted: false,
            duplicate: true,
        }));
        assert!(!upload_should_try_fallback(&UploadOutcome::Local(
            "mime".into()
        )));
    }

    #[test]
    fn upload_failure_message_keeps_previous_route_causes() {
        let msg = join_failures(
            "上传日志包失败: proxy connect timeout".to_string(),
            &["直连: 传输失败: connection refused".to_string()],
        );
        assert!(msg.contains("此前尝试"));
        assert!(msg.contains("直连"));
        assert!(msg.contains("proxy connect timeout"));
    }

    #[test]
    fn upload_error_body_truncates_on_char_boundary() {
        let body = "错误".repeat(300);
        let cut = truncate_body(&body);
        assert!(cut.len() <= 200);
        assert!(!cut.is_empty());
        assert!(cut.is_char_boundary(cut.len()));
    }
}
