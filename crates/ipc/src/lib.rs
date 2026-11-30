//! Authenticated local IPC between Rust Core and its peers (Python worker, MCP bridge).
//! Transport: Windows named pipe / Unix domain socket. Framing: u32 LE length + JSON (JSON-RPC 2.0).
mod address;
mod auth;
mod frame;

pub use address::Address;
pub use auth::{authenticate_with, client_hello, Hello, HandshakeError, ServerConfig, Token};
pub use frame::{read_frame, write_frame, FrameError, MAX_FRAME_BYTES};

use interprocess::local_socket::tokio::{prelude::*, Listener, Stream};
use serde_json::{json, Value};

/// Version of the RPC contract; both sides must match exactly.
pub const CONTRACT_VERSION: &str = "1.0";

pub struct Server {
    listener: Listener,
    address: Address,
}

impl Server {
    pub fn bind(cfg: &ServerConfig) -> std::io::Result<Server> {
        let listener = cfg.address.listen()?;
        Ok(Server { listener, address: cfg.address.clone() })
    }

    /// Accept the next raw connection. Call [`ServerConfig::authenticate`] before trusting it.
    pub async fn next_connection(&self) -> std::io::Result<Connection> {
        Ok(Connection::new(self.listener.accept().await?))
    }

    pub fn address(&self) -> &Address {
        &self.address
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.address.cleanup();
    }
}

pub struct Connection {
    stream: Stream,
    next_id: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum RpcError {
    #[error(transparent)]
    Frame(#[from] FrameError),
    #[error("connection closed")]
    Closed,
    #[error("remote error {code}: {message}")]
    Remote { code: i64, message: String, data: Option<Value> },
}

impl Connection {
    fn new(stream: Stream) -> Self {
        Connection { stream, next_id: 1 }
    }

    pub async fn recv(&mut self) -> Result<Option<Value>, FrameError> {
        read_frame(&mut self.stream).await
    }

    pub async fn send(&mut self, v: &Value) -> Result<(), FrameError> {
        write_frame(&mut self.stream, v).await
    }

    /// Client-side request/response (one outstanding call at a time).
    pub async fn call(&mut self, method: &str, params: Value) -> Result<Value, RpcError> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await?;
        let reply = self.recv().await?.ok_or(RpcError::Closed)?;
        if let Some(err) = reply.get("error") {
            return Err(RpcError::Remote {
                code: err.get("code").and_then(Value::as_i64).unwrap_or(-32000),
                message: err.get("message").and_then(Value::as_str).unwrap_or("").to_string(),
                data: err.get("data").cloned(),
            });
        }
        Ok(reply.get("result").cloned().unwrap_or(Value::Null))
    }
}

pub async fn connect(addr: &Address) -> std::io::Result<Connection> {
    Ok(Connection::new(Stream::connect(addr.name()?).await?))
}

/// Build a JSON-RPC success reply.
pub fn reply_ok(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// Build a JSON-RPC error reply.
pub fn reply_err(id: &Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut e = json!({"code": code, "message": message});
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": e})
}
