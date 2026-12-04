// API client trait and implementations

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone)]
pub struct ApiResponse {
    pub text: String,
}

#[derive(Debug)]
pub enum ApiError {
    NotImplemented,
    NetworkError(String),
    ParseError(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::NotImplemented => write!(f, "API not implemented"),
            ApiError::NetworkError(msg) => write!(f, "Network error: {msg}"),
            ApiError::ParseError(msg) => write!(f, "Parse error: {msg}"),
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

const API_BASE: &str = "http://loudlydawn.dev";

#[derive(Deserialize)]
struct ChatResponse {
    text: String,
}

#[derive(Deserialize)]
struct ChatError {
    error: String,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    prompt: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    images_base64: Option<&'a [String]>,
}

pub struct HttpApiClient;

impl ApiClient for HttpApiClient {
    fn send(&self, prompt: &str, images_base64: &[String]) -> Result<ApiResponse, ApiError> {
        if prompt.is_empty() && images_base64.is_empty() {
            return Ok(ApiResponse {
                text: String::new(),
            });
        }
        let configured_base = std::env::var("B2STEALTH_API_BASE_URL").unwrap_or_default();
        let base = configured_base.trim().trim_end_matches('/');
        let base = if base.is_empty() { API_BASE } else { base };
        let url = format!("{base}/chat/message");
        let body = ChatRequest {
            prompt,
            images_base64: (!images_base64.is_empty()).then_some(images_base64),
        };
        let resp = ureq::post(&url)
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|error| match error {
                ureq::Error::Status(status, response) => {
                    let message = match response.into_json::<ChatError>() {
                        Ok(body) => format!("HTTP {status}: {}", body.error),
                        Err(_) => format!("HTTP {status} from {url}"),
                    };
                    ApiError::NetworkError(message)
                }
                error => ApiError::NetworkError(error.to_string()),
            })?;
        let chat: ChatResponse = resp
            .into_json()
            .map_err(|e| ApiError::ParseError(e.to_string()))?;
        Ok(ApiResponse { text: chat.text })
    }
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
}
