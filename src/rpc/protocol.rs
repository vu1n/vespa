use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcRequest {
    pub id: String,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcResponse {
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl RpcRequest {
    pub fn new(method: &str, params: Value) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            method: method.to_string(),
            params,
        }
    }
}

impl RpcResponse {
    pub fn success(id: &str, result: Value) -> Self {
        Self {
            id: id.to_string(),
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn error(id: &str, msg: &str) -> Self {
        Self {
            id: id.to_string(),
            ok: false,
            result: None,
            error: Some(msg.to_string()),
        }
    }
}

/// Encode a message as a JSON line (with trailing newline).
pub fn encode_line<T: Serialize>(msg: &T) -> serde_json::Result<String> {
    let mut line = serde_json::to_string(msg)?;
    line.push('\n');
    Ok(line)
}

/// Decode a JSON line message.
pub fn decode_line<T: for<'de> Deserialize<'de>>(line: &str) -> serde_json::Result<T> {
    serde_json::from_str(line.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_request() {
        let req = RpcRequest::new("daemon.ping", serde_json::json!({}));
        let line = encode_line(&req).unwrap();
        assert!(line.ends_with('\n'));
        let decoded: RpcRequest = decode_line(&line).unwrap();
        assert_eq!(decoded.method, "daemon.ping");
        assert_eq!(decoded.id, req.id);
    }

    #[test]
    fn test_roundtrip_response() {
        let resp = RpcResponse::success("test-id", serde_json::json!({"status": "ok"}));
        let line = encode_line(&resp).unwrap();
        let decoded: RpcResponse = decode_line(&line).unwrap();
        assert!(decoded.ok);
        assert_eq!(decoded.id, "test-id");
    }

    #[test]
    fn test_error_response() {
        let resp = RpcResponse::error("test-id", "something broke");
        let line = encode_line(&resp).unwrap();
        let decoded: RpcResponse = decode_line(&line).unwrap();
        assert!(!decoded.ok);
        assert_eq!(decoded.error.unwrap(), "something broke");
    }
}
