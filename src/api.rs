// API client trait and implementations

use serde_json::{json, Value};
use std::fmt;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ApiResponse {
    pub text: String,
}

#[derive(Debug)]
pub enum ApiError {
    NotImplemented,
    NetworkError(String),
    ParseError(String),
    ConfigError(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::NotImplemented => write!(f, "API not implemented"),
            ApiError::NetworkError(msg) => write!(f, "Network error: {msg}"),
            ApiError::ParseError(msg) => write!(f, "Parse error: {msg}"),
            ApiError::ConfigError(msg) => write!(f, "Config error: {msg}"),
        }
    }
}

impl std::error::Error for ApiError {}

pub trait ApiClient {
    fn send(&self, prompt: &str, images_base64: &[String]) -> Result<ApiResponse, ApiError>;
}

pub struct MockApiClient;

impl ApiClient for MockApiClient {
    fn send(&self, prompt: &str, images_base64: &[String]) -> Result<ApiResponse, ApiError> {
        if prompt.is_empty() && images_base64.is_empty() {
            return Ok(ApiResponse {
                text: String::new(),
            });
        }
        let mut text = prompt.to_string();
        if !images_base64.is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!("[{} image(s)]", images_base64.len()));
        }
        Ok(ApiResponse { text })
    }
}

/// Default endpoint: a local OpenAI-compatible proxy (e.g. CLIProxyAPI).
const DEFAULT_BASE_URL: &str = "http://127.0.0.1:8317/v1";
/// Reasoning effort sent when `.env` sets none. `off` omits the field.
const DEFAULT_REASONING_EFFORT: &str = "high";
const EMPTY_IMAGE_PROMPT: &str = "Trả lời các câu hỏi trong ảnh.";
/// Default instruction sent with every request: answers only, no analysis.
const DEFAULT_SYSTEM_PROMPT: &str = r#"Bạn trả lời câu hỏi trong văn bản hoặc hình ảnh.
Chỉ ghi đáp án, mỗi câu một dòng. Không giải thích, không phân tích, không viết thêm chữ nào khác, không thêm dấu chấm cuối dòng.
Trả lời đủ tất cả các câu, không bỏ câu nào. Câu không đánh số thì đánh số theo thứ tự xuất hiện.
Với câu có phương án, chỉ được chọn trong các phương án có sẵn của đề, tuyệt đối không tự nghĩ ra đáp án khác. Chép nội dung đáp án nguyên văn từ đề.

Định dạng theo từng loại câu (mỗi dòng dưới đây là một ví dụ):
Trắc nghiệm một đáp án:
Câu 1: A. Tiếp tục hòa hoãn với Trung Hoa Dân quốc
Trắc nghiệm nhiều đáp án đúng (ghi tất cả đáp án đúng theo thứ tự chữ cái, cách nhau bằng dấu chấm phẩy):
Câu 2: A. Việt Nam; C. Thái Lan
Đúng/sai có các ý a, b, c, d:
Câu 3: a) Đúng; b) Sai; c) Đúng; d) Sai
Điền đáp án hoặc trả lời ngắn (không có phương án):
Câu 4: 144"#;

/// Connection settings. Values from `.env` are embedded at build time
/// (see `build.rs`); environment variables of the same name override them
/// at run time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub system_prompt: String,
    /// Sent as `reasoning_effort`; empty means the field is left out.
    pub reasoning_effort: String,
}

impl ApiConfig {
    pub fn load() -> Self {
        Self::resolve(|name| std::env::var(name).ok())
    }

    fn resolve(runtime: impl Fn(&str) -> Option<String>) -> Self {
        let pick = |name: &str, embedded: Option<&'static str>| {
            runtime(name)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .or_else(|| embedded.map(|v| v.trim().to_string()))
                .unwrap_or_default()
        };
        let base_url = pick(
            "B2STEALTH_API_BASE_URL",
            option_env!("B2STEALTH_API_BASE_URL_EMBEDDED"),
        );
        let base_url = base_url.trim_end_matches('/');
        Self {
            base_url: if base_url.is_empty() {
                DEFAULT_BASE_URL.to_string()
            } else {
                base_url.to_string()
            },
            reasoning_effort: {
                let effort = pick(
                    "B2STEALTH_REASONING_EFFORT",
                    option_env!("B2STEALTH_REASONING_EFFORT_EMBEDDED"),
                );
                match effort.to_ascii_lowercase().as_str() {
                    "" => DEFAULT_REASONING_EFFORT.to_string(),
                    "off" => String::new(),
                    _ => effort,
                }
            },
            model: pick("B2STEALTH_MODEL", option_env!("B2STEALTH_MODEL_EMBEDDED")),
            api_key: pick("B2STEALTH_API_KEY", option_env!("B2STEALTH_API_KEY_EMBEDDED")),
            system_prompt: {
                let custom = pick(
                    "B2STEALTH_SYSTEM_PROMPT",
                    option_env!("B2STEALTH_SYSTEM_PROMPT_EMBEDDED"),
                );
                if custom.is_empty() {
                    DEFAULT_SYSTEM_PROMPT.to_string()
                } else {
                    custom
                }
            },
        }
    }
}

fn build_request(
    model: &str,
    reasoning_effort: &str,
    system: &str,
    prompt: &str,
    images_base64: &[String],
) -> Value {
    let content = if images_base64.is_empty() {
        json!(prompt)
    } else {
        let text = if prompt.is_empty() { EMPTY_IMAGE_PROMPT } else { prompt };
        let mut parts = vec![json!({"type": "text", "text": text})];
        parts.extend(
            images_base64
                .iter()
                .map(|url| json!({"type": "image_url", "image_url": {"url": url}})),
        );
        Value::Array(parts)
    };
    let mut body = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": content},
        ],
        "stream": false,
    });
    if !reasoning_effort.is_empty() {
        body["reasoning_effort"] = json!(reasoning_effort);
    }
    body
}

fn parse_response(body: &Value) -> Result<String, ApiError> {
    let content = &body["choices"][0]["message"]["content"];
    match content {
        Value::String(text) => Ok(text.clone()),
        // Some servers return content as an array of text parts.
        Value::Array(parts) => Ok(parts
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("")),
        _ => Err(ApiError::ParseError(
            "response has no choices[0].message.content".to_string(),
        )),
    }
}

fn error_message(body: &Value) -> Option<String> {
    let error = &body["error"];
    error["message"]
        .as_str()
        .or_else(|| error.as_str())
        .map(str::to_string)
}

/// OpenAI-compatible `/chat/completions` client.
pub struct HttpApiClient {
    config: ApiConfig,
}

impl HttpApiClient {
    pub fn new(config: ApiConfig) -> Self {
        Self { config }
    }

    pub fn from_env() -> Self {
        Self::new(ApiConfig::load())
    }
}

impl ApiClient for HttpApiClient {
    fn send(&self, prompt: &str, images_base64: &[String]) -> Result<ApiResponse, ApiError> {
        if prompt.is_empty() && images_base64.is_empty() {
            return Ok(ApiResponse {
                text: String::new(),
            });
        }
        if self.config.model.is_empty() {
            return Err(ApiError::ConfigError(
                "no model set; add B2STEALTH_MODEL to .env and rebuild".to_string(),
            ));
        }
        let url = format!("{}/chat/completions", self.config.base_url);
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout(Duration::from_secs(300))
            .build();
        let mut request = agent.post(&url).set("Content-Type", "application/json");
        if !self.config.api_key.is_empty() {
            request = request.set("Authorization", &format!("Bearer {}", self.config.api_key));
        }
        let resp = request
            .send_json(build_request(
                &self.config.model,
                &self.config.reasoning_effort,
                &self.config.system_prompt,
                prompt,
                images_base64,
            ))
            .map_err(|error| match error {
                ureq::Error::Status(status, response) => {
                    let detail = response
                        .into_json::<Value>()
                        .ok()
                        .and_then(|body| error_message(&body));
                    ApiError::NetworkError(match detail {
                        Some(detail) => format!("HTTP {status}: {detail}"),
                        None => format!("HTTP {status} from {url}"),
                    })
                }
                error => ApiError::NetworkError(error.to_string()),
            })?;
        let body: Value = resp
            .into_json()
            .map_err(|e| ApiError::ParseError(e.to_string()))?;
        Ok(ApiResponse {
            text: parse_response(&body)?,
        })
    }
}

/// Runs `client.send` on a background thread and hands the result to
/// `on_done` there, so the caller's UI thread never blocks on the network.
pub fn send_async<C, F>(client: C, prompt: String, images_base64: Vec<String>, on_done: F)
where
    C: ApiClient + Send + 'static,
    F: FnOnce(Result<ApiResponse, ApiError>) + Send + 'static,
{
    std::thread::spawn(move || on_done(client.send(&prompt, &images_base64)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mock_send_empty() {
        let client = MockApiClient;
        let result = client.send("", &[]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().text, "");
    }

    #[test]
    fn test_mock_send_single() {
        let client = MockApiClient;
        let result = client.send("hello world", &[]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().text, "hello world");
    }

    #[test]
    fn test_mock_send_multiple() {
        let client = MockApiClient;
        let result = client.send("first\n----\nsecond\n----\nthird", &[]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().text, "first\n----\nsecond\n----\nthird");
    }

    #[test]
    fn test_mock_send_images() {
        let client = MockApiClient;
        let images = vec![
            "data:image/png;base64,a".to_string(),
            "data:image/png;base64,b".to_string(),
        ];
        let result = client.send("", &images);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().text, "[2 image(s)]");
    }

    #[test]
    fn test_api_error_display() {
        assert_eq!(
            format!("{}", ApiError::NotImplemented),
            "API not implemented"
        );
        assert_eq!(
            format!("{}", ApiError::NetworkError("timeout".to_string())),
            "Network error: timeout"
        );
        assert_eq!(
            format!("{}", ApiError::ParseError("bad json".to_string())),
            "Parse error: bad json"
        );
    }

    #[test]
    fn test_api_response_clone() {
        let response = ApiResponse {
            text: "cloneable".to_string(),
        };
        let cloned = response.clone();
        assert_eq!(cloned.text, "cloneable");
    }

    #[test]
    fn test_request_text_only() {
        let body = build_request("m", "high", "sys", "hi", &[]);
        assert_eq!(body["model"], "m");
        assert_eq!(body["reasoning_effort"], "high");
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][0]["content"], "sys");
        assert_eq!(body["messages"][1]["role"], "user");
        assert_eq!(body["messages"][1]["content"], "hi");
        assert_eq!(body["stream"], false);
    }

    #[test]
    fn test_request_with_images() {
        let images = vec!["data:image/png;base64,a".to_string()];
        let body = build_request("m", "", "sys", "", &images);
        assert!(body.get("reasoning_effort").is_none());
        let parts = &body["messages"][1]["content"];
        assert_eq!(parts[0]["type"], "text");
        assert_eq!(parts[0]["text"], EMPTY_IMAGE_PROMPT);
        assert_eq!(parts[1]["type"], "image_url");
        assert_eq!(parts[1]["image_url"]["url"], "data:image/png;base64,a");
    }

    #[test]
    fn test_parse_response() {
        let body = json!({"choices": [{"message": {"role": "assistant", "content": "ok"}}]});
        assert_eq!(parse_response(&body).unwrap(), "ok");
        let parts = json!({"choices": [{"message": {"content": [{"type": "text", "text": "a"}, {"type": "text", "text": "b"}]}}]});
        assert_eq!(parse_response(&parts).unwrap(), "ab");
        assert!(parse_response(&json!({"choices": []})).is_err());
    }

    #[test]
    fn test_error_message() {
        assert_eq!(
            error_message(&json!({"error": {"message": "bad key"}})).as_deref(),
            Some("bad key")
        );
        assert_eq!(error_message(&json!({"error": "nope"})).as_deref(), Some("nope"));
        assert_eq!(error_message(&json!({})), None);
    }

    #[test]
    fn test_config_runtime_overrides() {
        let config = ApiConfig::resolve(|name| match name {
            "B2STEALTH_API_BASE_URL" => Some("http://example.test/v1/".to_string()),
            "B2STEALTH_MODEL" => Some("model-x".to_string()),
            "B2STEALTH_API_KEY" => Some("sk-test".to_string()),
            _ => None,
        });
        assert_eq!(config.base_url, "http://example.test/v1");
        assert_eq!(config.model, "model-x");
        assert_eq!(config.api_key, "sk-test");
        assert_eq!(config.system_prompt, DEFAULT_SYSTEM_PROMPT);
    }

    #[test]
    fn test_config_reasoning_effort() {
        let effort = |value: Option<&str>| {
            ApiConfig::resolve(|name| match name {
                "B2STEALTH_REASONING_EFFORT" => value.map(str::to_string),
                _ => None,
            })
            .reasoning_effort
        };
        assert_eq!(effort(Some("high")), "high");
        assert_eq!(effort(Some("OFF")), "");
        if option_env!("B2STEALTH_REASONING_EFFORT_EMBEDDED").is_none() {
            assert_eq!(effort(None), DEFAULT_REASONING_EFFORT);
        }
    }

    #[test]
    fn test_send_async_delivers_result() {
        let (tx, rx) = std::sync::mpsc::channel();
        send_async(MockApiClient, "ping".to_string(), Vec::new(), move |r| {
            tx.send(r.map(|r| r.text).map_err(|e| e.to_string())).unwrap();
        });
        let result = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(result.unwrap(), "ping");
    }

    /// Hits the real endpoint from `.env`. Run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn live_endpoint_roundtrip() {
        let reply = HttpApiClient::from_env()
            .send(
                "Câu 1: Thủ đô của Việt Nam là?
A. Huế
B. Hà Nội
C. Đà Nẵng
D. Sài Gòn
                 Câu 2: 2 + 2 = ?
A. 3
B. 5
C. 4
D. 22",
                &[],
            )
            .expect("live request");
        assert!(!reply.text.trim().is_empty());
        println!("live reply: {}", reply.text);
    }
}
