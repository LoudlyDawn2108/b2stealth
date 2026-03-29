// API client trait and implementations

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
    fn send(&self, entries: &[String]) -> Result<ApiResponse, ApiError>;
}

pub struct MockApiClient;

impl ApiClient for MockApiClient {
    fn send(&self, entries: &[String]) -> Result<ApiResponse, ApiError> {
        if entries.is_empty() {
            return Ok(ApiResponse {
                text: String::new(),
            });
        }
        let text = entries.join("\n---\n");
        Ok(ApiResponse { text })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mock_send_empty() {
        let client = MockApiClient;
        let result = client.send(&[]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().text, "");
    }

    #[test]
    fn test_mock_send_single() {
        let client = MockApiClient;
        let result = client.send(&["hello world".to_string()]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().text, "hello world");
    }

    #[test]
    fn test_mock_send_multiple() {
        let client = MockApiClient;
        let entries = vec![
            "first".to_string(),
            "second".to_string(),
            "third".to_string(),
        ];
        let result = client.send(&entries);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().text, "first\n---\nsecond\n---\nthird");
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
