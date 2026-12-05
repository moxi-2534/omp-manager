//! Talking to a custom provider's HTTP endpoint: model discovery (ticket #3)
//! and the two-stage connectivity check (ticket #4).

use std::time::Duration;

use serde_json::{Value, json};

use crate::models::Provider;

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq, Eq)]
pub enum ProbeError {
    Unauthorized,
    NotFound,
    Timeout,
    BadResponse(String),
    Network(String),
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProbeError::Unauthorized => write!(f, "401 密钥无效"),
            ProbeError::NotFound => write!(f, "404 端点或模型不存在"),
            ProbeError::Timeout => write!(f, "超时"),
            ProbeError::BadResponse(m) => write!(f, "响应格式不对：{m}"),
            ProbeError::Network(m) => write!(f, "网络错误：{m}"),
        }
    }
}

fn endpoint(base: &str, path: &str) -> String {
    format!("{}{}", base.trim_end_matches('/'), path)
}

fn classify(err: ureq::Error) -> ProbeError {
    match err {
        ureq::Error::Status(401 | 403, _) => ProbeError::Unauthorized,
        ureq::Error::Status(404, _) => ProbeError::NotFound,
        ureq::Error::Status(code, _) => ProbeError::BadResponse(format!("HTTP {code}")),
        ureq::Error::Transport(t) => {
            if t.to_string().to_lowercase().contains("timed out") {
                ProbeError::Timeout
            } else {
                ProbeError::Network(t.to_string())
            }
        }
    }
}

/// Accepts the three shapes gateways actually return.
pub fn parse_model_ids(body: &Value) -> Vec<String> {
    let items = if let Some(data) = body.get("data").and_then(Value::as_array) {
        data
    } else if let Some(models) = body.get("models").and_then(Value::as_array) {
        models
    } else if let Some(arr) = body.as_array() {
        arr
    } else {
        return Vec::new();
    };
    let mut ids: Vec<String> = items
        .iter()
        .filter_map(|m| {
            m.get("id")
                .or_else(|| m.get("name"))
                .and_then(Value::as_str)
                .or_else(|| m.as_str())
                .map(str::to_string)
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

pub fn fetch_models(base_url: &str, api_key: &str) -> Result<Vec<String>, ProbeError> {
    let resp = ureq::get(&endpoint(base_url, "/models"))
        .set("Authorization", &format!("Bearer {api_key}"))
        .timeout(TIMEOUT)
        .call()
        .map_err(classify)?;
    let body: Value = resp
        .into_json()
        .map_err(|e| ProbeError::BadResponse(e.to_string()))?;
    let ids = parse_model_ids(&body);
    if ids.is_empty() {
        return Err(ProbeError::BadResponse("没有找到模型 id".into()));
    }
    Ok(ids)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageResult {
    Ok,
    NoToolSupport,
    Unauthorized,
    NotFound,
    Timeout,
    Other(String),
}

impl StageResult {
    pub fn is_ok(&self) -> bool {
        matches!(self, StageResult::Ok)
    }
}

impl std::fmt::Display for StageResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StageResult::Ok => write!(f, "通过"),
            StageResult::NoToolSupport => write!(f, "无 tool 支持"),
            StageResult::Unauthorized => write!(f, "401 密钥无效"),
            StageResult::NotFound => write!(f, "404 端点或模型不存在"),
            StageResult::Timeout => write!(f, "超时"),
            StageResult::Other(m) => write!(f, "{m}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TestReport {
    pub chat: StageResult,
    pub tools: Option<StageResult>,
}

pub fn test_provider(provider: &Provider, model: &str) -> TestReport {
    let (Some(base), Some(key)) = (provider.base_url.as_deref(), provider.api_key.as_deref()) else {
        return TestReport {
            chat: StageResult::Other("缺少 baseUrl 或 apiKey".into()),
            tools: None,
        };
    };
    let api = provider.api.as_deref().unwrap_or("openai-completions");
    let chat = match chat_request(api, base, key, model) {
        Ok(()) => StageResult::Ok,
        Err(e) => status_to_stage(e),
    };
    if !chat.is_ok() {
        return TestReport { chat, tools: None };
    }
    let tools = match tool_request(api, base, key, model) {
        Some(result) => Some(result),
        None => None,
    };
    TestReport { chat, tools }
}

fn status_to_stage(e: ProbeError) -> StageResult {
    match e {
        ProbeError::Unauthorized => StageResult::Unauthorized,
        ProbeError::NotFound => StageResult::NotFound,
        ProbeError::Timeout => StageResult::Timeout,
        other => StageResult::Other(other.to_string()),
    }
}

fn post_json(url: &str, key: &str, body: Value) -> Result<(u16, String), ProbeError> {
    let resp = ureq::post(url)
        .set("Authorization", &format!("Bearer {key}"))
        .timeout(TIMEOUT)
        .send_json(body);
    match resp {
        Ok(r) => {
            let status = r.status();
            let text = r.into_string().unwrap_or_default();
            Ok((status, text))
        }
        Err(ureq::Error::Status(401 | 403, _)) => Err(ProbeError::Unauthorized),
        Err(ureq::Error::Status(404, _)) => Err(ProbeError::NotFound),
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            Err(ProbeError::BadResponse(format!("HTTP {code}: {}", truncate(&text))))
        }
        Err(ureq::Error::Transport(t)) => {
            if t.to_string().to_lowercase().contains("timed out") {
                Err(ProbeError::Timeout)
            } else {
                Err(ProbeError::Network(t.to_string()))
            }
        }
    }
}

fn truncate(s: &str) -> String {
    s.chars().take(200).collect()
}

fn what(body: &str) -> ProbeError {
    ProbeError::BadResponse(body.to_string())
}

fn chat_request(api: &str, base: &str, key: &str, model: &str) -> Result<(), ProbeError> {
    match api {
        "openai-responses" => {
            let body = json!({ "model": model, "input": "ping", "max_output_tokens": 16 });
            let (status, text) = post_json(&endpoint(base, "/responses"), key, body)?;
            if status == 200 { Ok(()) } else { Err(what(&text)) }
        }
        "anthropic-messages" => {
            let body = json!({
                "model": model, "max_tokens": 1,
                "messages": [{ "role": "user", "content": "ping" }]
            });
            let (status, text) = post_json(&endpoint(base, "/messages"), key, body)?;
            if status == 200 { Ok(()) } else { Err(what(&text)) }
        }
        "google-generative-ai" => Err(ProbeError::BadResponse("v1 不支持该协议".into())),
        _ => {
            let body = json!({
                "model": model, "max_tokens": 1,
                "messages": [{ "role": "user", "content": "ping" }]
            });
            let (status, text) = post_json(&endpoint(base, "/chat/completions"), key, body)?;
            if status == 200 { Ok(()) } else { Err(what(&text)) }
        }
    }
}

fn tool_request(api: &str, base: &str, key: &str, model: &str) -> Option<StageResult> {
    let (path, body) = match api {
        "openai-responses" => (
            "/responses",
            json!({
                "model": model,
                "input": "call ping",
                "max_output_tokens": 32,
                "tools": [{ "type": "function", "name": "ping", "parameters": { "type": "object", "properties": {} } }],
                "tool_choice": "required"
            }),
        ),
        "anthropic-messages" => (
            "/messages",
            json!({
                "model": model, "max_tokens": 32,
                "messages": [{ "role": "user", "content": "call ping" }],
                "tools": [{ "name": "ping", "description": "probe", "input_schema": { "type": "object", "properties": {} } }],
                "tool_choice": { "type": "any" }
            }),
        ),
        "google-generative-ai" => return None,
        _ => (
            "/chat/completions",
            json!({
                "model": model, "max_tokens": 32,
                "messages": [{ "role": "user", "content": "call ping" }],
                "tools": [{ "type": "function", "function": { "name": "ping", "description": "probe", "parameters": { "type": "object", "properties": {} } } }],
                "tool_choice": "required"
            }),
        ),
    };
    Some(match post_json(&endpoint(base, path), key, body) {
        Ok((200, _)) => StageResult::Ok,
        Ok((status, text)) => {
            if text.to_lowercase().contains("tool") {
                StageResult::NoToolSupport
            } else {
                StageResult::Other(format!("HTTP {status}"))
            }
        }
        Err(e) => match &e {
            ProbeError::BadResponse(text) if text.to_lowercase().contains("tool") => {
                StageResult::NoToolSupport
            }
            _ => status_to_stage(e),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_openai_shape() {
        let body = json!({ "data": [{ "id": "b" }, { "id": "a" }] });
        assert_eq!(parse_model_ids(&body), vec!["a", "b"]);
    }

    #[test]
    fn parses_bare_array_and_models_key() {
        assert_eq!(parse_model_ids(&json!([{ "id": "x" }])), vec!["x"]);
        assert_eq!(parse_model_ids(&json!({ "models": [{ "name": "y" }] })), vec!["y"]);
        assert_eq!(parse_model_ids(&json!({ "data": ["z"] })), vec!["z"]);
    }

    #[test]
    fn unknown_shape_is_empty() {
        assert!(parse_model_ids(&json!({ "error": "nope" })).is_empty());
        assert!(parse_model_ids(&json!(42)).is_empty());
    }

    #[test]
    fn endpoint_join_drops_trailing_slash() {
        assert_eq!(endpoint("https://x/v1/", "/models"), "https://x/v1/models");
        assert_eq!(endpoint("https://x/v1", "/models"), "https://x/v1/models");
    }
}
