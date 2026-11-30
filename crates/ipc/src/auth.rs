use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::{reply_err, reply_ok, Address, Connection};

/// Shared secret given to a spawned peer through stdin (never the command line).
#[derive(Clone)]
pub struct Token(String);

impl Token {
    pub fn generate() -> Token {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).expect("os randomness");
        Token(hex::encode(b))
    }
    pub fn from_string(s: String) -> Token {
        Token(s)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn matches(&self, other: &str) -> bool {
        let (a, b) = (self.0.as_bytes(), other.as_bytes());
        a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(<redacted>)")
    }
}

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub address: Address,
    pub token: Token,
    pub contract_version: String,
    pub hello_timeout: Duration,
}

#[derive(Debug, Clone)]
pub struct Hello {
    pub peer_id: String,
    pub contract_version: String,
}

#[derive(Debug, thiserror::Error)]
pub enum HandshakeError {
    #[error("bad token")]
    BadToken,
    #[error("contract version mismatch: server {server}, client {client}")]
    VersionMismatch { server: String, client: String },
    #[error("no hello within the timeout")]
    Timeout,
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("rejected by server: {0}")]
    Rejected(String),
}

#[derive(Deserialize)]
struct HelloParams {
    token: String,
    contract_version: String,
    peer_id: String,
}

const UNAUTHORIZED: i64 = -32001;

impl ServerConfig {
    /// First frame must be `hello` with the right token and contract version, within `hello_timeout`.
    pub async fn authenticate(&self, conn: &mut Connection) -> Result<Hello, HandshakeError> {
        let token = self.token.clone();
        authenticate_with(conn, &self.contract_version, self.hello_timeout, move |t, peer| {
            token.matches(t).then(|| peer.to_string())
        })
        .await
    }
}

/// Handshake with a custom token check. `verify(token, claimed_peer_id)` returns the trusted peer id
/// (e.g. the registered client id for that token) or `None` to reject.
pub async fn authenticate_with(
    conn: &mut Connection,
    contract_version: &str,
    hello_timeout: Duration,
    verify: impl FnOnce(&str, &str) -> Option<String>,
) -> Result<Hello, HandshakeError> {
    {
        let frame = tokio::time::timeout(hello_timeout, conn.recv())
            .await
            .map_err(|_| HandshakeError::Timeout)?
            .map_err(|e| HandshakeError::Protocol(e.to_string()))?
            .ok_or_else(|| HandshakeError::Protocol("closed before hello".into()))?;
        let id = frame.get("id").cloned().unwrap_or(Value::Null);
        if frame.get("method").and_then(Value::as_str) != Some("hello") {
            let _ = conn.send(&reply_err(&id, UNAUTHORIZED, "unauthorized", None)).await;
            return Err(HandshakeError::Protocol("first message must be hello".into()));
        }
        let p: HelloParams = serde_json::from_value(frame.get("params").cloned().unwrap_or(Value::Null))
            .map_err(|e| HandshakeError::Protocol(e.to_string()))?;
        let Some(peer_id) = verify(&p.token, &p.peer_id) else {
            let _ = conn.send(&reply_err(&id, UNAUTHORIZED, "unauthorized", None)).await;
            return Err(HandshakeError::BadToken);
        };
        if p.contract_version != contract_version {
            let msg = format!("contract version mismatch: server {contract_version}, client {}", p.contract_version);
            let _ = conn.send(&reply_err(&id, UNAUTHORIZED, &msg, None)).await;
            return Err(HandshakeError::VersionMismatch {
                server: contract_version.to_string(),
                client: p.contract_version,
            });
        }
        conn.send(&reply_ok(&id, json!({"ok": true}))).await.map_err(|e| HandshakeError::Protocol(e.to_string()))?;
        Ok(Hello { peer_id, contract_version: p.contract_version })
    }
}

/// Client side of the handshake.
pub async fn client_hello(
    conn: &mut Connection,
    token: &str,
    contract_version: &str,
    peer_id: &str,
) -> Result<(), HandshakeError> {
    let params = json!({"token": token, "contract_version": contract_version, "peer_id": peer_id});
    match conn.call("hello", params).await {
        Ok(_) => Ok(()),
        Err(crate::RpcError::Remote { message, .. }) => Err(HandshakeError::Rejected(message)),
        Err(e) => Err(HandshakeError::Rejected(e.to_string())),
    }
}
