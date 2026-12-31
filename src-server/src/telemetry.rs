use std::{
    collections::VecDeque,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::{app_context::AppHandle, extensions::AppHandleExt};

pub const DEFAULT_TELEMETRY_ENDPOINT: &str = "https://fnbilibili.hwxbox.cn/api/v1/error-logs";
const INITIAL_DELAY_SECS: u64 = 60;
const REPORT_INTERVAL_SECS: u64 = 600; // 每 10 分钟上报一次
const MAX_PENDING_ERRORS: usize = 200;
const MAX_BATCH_SIZE: usize = 50;
const MAX_FIELD_BYTES: usize = 4000;

static PENDING_ERRORS: OnceLock<Mutex<VecDeque<Value>>> = OnceLock::new();
static TELEMETRY_NOTIFY: OnceLock<Notify> = OnceLock::new();
static TELEMETRY_ENABLED: AtomicBool = AtomicBool::new(false);

fn pending_queue() -> &'static Mutex<VecDeque<Value>> {
    PENDING_ERRORS.get_or_init(|| Mutex::new(VecDeque::with_capacity(MAX_PENDING_ERRORS)))
}

fn telemetry_notify() -> &'static Notify {
    TELEMETRY_NOTIFY.get_or_init(Notify::new)
}

pub fn set_enabled(enabled: bool) {
    TELEMETRY_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn clear_pending_errors() {
    pending_queue().lock().clear();
}

pub fn notify_config_changed() {
    telemetry_notify().notify_one();
}

/// 仅在开启用户体验改进计划时采集 ERROR 级别日志并脱敏入队
/// 注意：此函数在 tracing 日志写入路径中同步调用，严禁获取 Config 等业务锁以免与持锁日志发生死锁
pub fn capture_log_if_error(json_raw: &str) {
    if !TELEMETRY_ENABLED.load(Ordering::Relaxed) {
        return;
    }

    let trimmed = json_raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let Ok(mut parsed) = serde_json::from_str::<Value>(trimmed) else {
        return;
    };
    let is_error = parsed
        .get("level")
        .and_then(Value::as_str)
        .is_some_and(|lvl| lvl.eq_ignore_ascii_case("ERROR"));
    if !is_error {
        return;
    }

    // 避免采集上报任务自身的调试信息
    if parsed
        .get("target")
        .and_then(Value::as_str)
        .is_some_and(|t| t.contains("::telemetry"))
    {
        return;
    }

    sanitize_value(&mut parsed);

    let mut queue = pending_queue().lock();
    if queue.len() >= MAX_PENDING_ERRORS {
        queue.pop_front();
    }
    queue.push_back(parsed);
}

fn sanitize_value(value: &mut Value) {
    match value {
        Value::String(s) => {
            *s = sanitize_text(s);
        }
        Value::Array(arr) => {
            for item in arr {
                sanitize_value(item);
            }
        }
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                let kl = k.to_lowercase();
                if matches!(
                    kl.as_str(),
                    "sessdata" | "bili_jct" | "cookie" | "authorization" | "token" | "api_token"
                ) {
                    *v = Value::String("[REDACTED]".to_string());
                } else {
                    sanitize_value(v);
                }
            }
        }
        _ => {}
    }
}

fn mask_kv_secret(input: &str, key: &str) -> String {
    let lower_key = key.to_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(pos) = find_ascii_case_insensitive(rest, &lower_key) {
        out.push_str(&rest[..pos]);
        out.push_str(&rest[pos..pos + key.len()]);
        let after_key = &rest[pos + key.len()..];

        let mut chars = after_key.char_indices();
        let Some((_, sep)) = chars.next() else {
            rest = "";
            break;
        };
        if sep == '=' || sep == ':' {
            out.push(sep);
            let value_part = &after_key[sep.len_utf8()..];
            let trimmed_start = value_part.len() - value_part.trim_start().len();
            out.push_str(&value_part[..trimmed_start]);
            let val_slice = &value_part[trimmed_start..];
            let end_idx = val_slice
                .find([';', '&', '"', '\'', '\n', '\r', ' ', ','])
                .unwrap_or(val_slice.len());
            if end_idx > 0 {
                out.push_str("[REDACTED]");
                rest = &val_slice[end_idx..];
            } else {
                rest = val_slice;
            }
        } else {
            rest = after_key;
        }
    }
    out.push_str(rest);
    out
}

fn find_ascii_case_insensitive(haystack: &str, needle_lower: &str) -> Option<usize> {
    let hb = haystack.as_bytes();
    let nb = needle_lower.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return None;
    }
    for i in 0..=hb.len() - nb.len() {
        if hb[i..i + nb.len()]
            .iter()
            .zip(nb.iter())
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return Some(i);
        }
    }
    None
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...[truncated]", &s[..end])
}

fn sanitize_text(input: &str) -> String {
    let mut s = input.to_string();
    for secret_key in [
        "SESSDATA",
        "bili_jct",
        "DedeUserID",
        "TRIM_API_TOKEN",
        "Authorization",
        "Cookie",
    ] {
        if find_ascii_case_insensitive(&s, &secret_key.to_lowercase()).is_some() {
            s = mask_kv_secret(&s, secret_key);
        }
    }
    truncate_utf8(&s, MAX_FIELD_BYTES)
}

fn drain_batch(max_items: usize) -> Vec<Value> {
    let mut queue = pending_queue().lock();
    let count = queue.len().min(max_items);
    let mut batch = Vec::with_capacity(count);
    for _ in 0..count {
        if let Some(item) = queue.pop_front() {
            batch.push(item);
        }
    }
    batch
}

fn requeue_batch(batch: Vec<Value>) {
    let mut queue = pending_queue().lock();
    for item in batch.into_iter().rev() {
        if queue.len() >= MAX_PENDING_ERRORS {
            break;
        }
        queue.push_front(item);
    }
}

pub fn spawn(app: AppHandle) {
    tokio::spawn(async move {
        let endpoint = std::env::var("TELEMETRY_ENDPOINT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_TELEMETRY_ENDPOINT.to_string());

        let client = match reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent(format!("BiVideoDownloader/{}", env!("CARGO_PKG_VERSION")))
            .build()
        {
            Ok(c) => c,
            Err(_) => return,
        };

        tokio::time::sleep(Duration::from_secs(INITIAL_DELAY_SECS)).await;

        loop {
            let enabled = TELEMETRY_ENABLED.load(Ordering::Relaxed);
            if enabled {
                let batch = drain_batch(MAX_BATCH_SIZE);
                if !batch.is_empty() {
                    let instance_id = app.get_config().read().telemetry_instance_id.clone();
                    let payload = json!({
                        "schema_version": 1,
                        "app_name": "bilibili-video-downloader",
                        "app_version": env!("CARGO_PKG_VERSION"),
                        "os": std::env::consts::OS,
                        "arch": std::env::consts::ARCH,
                        "instance_id": instance_id,
                        "sent_at": chrono::Utc::now().to_rfc3339(),
                        "error_count": batch.len(),
                        "errors": batch,
                    });

                    let Ok(body) = serde_json::to_string(&payload) else {
                        continue;
                    };
                    match client
                        .post(&endpoint)
                        .header(reqwest::header::CONTENT_TYPE, "application/json")
                        .body(body)
                        .send()
                        .await
                    {
                        Ok(resp) if resp.status().is_success() => {
                            tracing::debug!(
                                count = payload["error_count"].as_u64().unwrap_or(0),
                                "错误日志上报成功"
                            );
                        }
                        Ok(resp) if resp.status().is_server_error() => {
                            tracing::debug!(status = %resp.status(), "错误日志上报服务端异常，稍后重试");
                            requeue_batch(batch);
                        }
                        Ok(resp) => {
                            tracing::debug!(status = %resp.status(), "错误日志上报被服务端拒绝，已丢弃");
                        }
                        Err(err) => {
                            tracing::debug!("错误日志上报网络失败，稍后重试: {err}");
                            requeue_batch(batch);
                        }
                    }
                }
            }

            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(REPORT_INTERVAL_SECS)) => {}
                () = telemetry_notify().notified() => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_sensitive_cookies_and_tokens() {
        let raw = "请求失败 Cookie: SESSDATA=abc123def; bili_jct=xyz789; DedeUserID=12345";
        let masked = sanitize_text(raw);
        assert!(!masked.contains("abc123def"));
        assert!(!masked.contains("xyz789"));
        assert!(!masked.contains("12345"));
        assert!(masked.contains("[REDACTED]"));
    }

    #[test]
    fn sanitizes_json_secret_fields() {
        let mut val = json!({
            "level": "ERROR",
            "sessdata": "secret-value",
            "fields": {
                "message": "err with SESSDATA=my_cookie&foo=bar"
            }
        });
        sanitize_value(&mut val);
        assert_eq!(val["sessdata"], "[REDACTED]");
        assert!(
            !val["fields"]["message"]
                .as_str()
                .expect("msg")
                .contains("my_cookie")
        );
    }
}
