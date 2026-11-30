use std::path::Path;
use std::sync::Mutex;

use sha2::{Digest, Sha256};
use storage::rusqlite::{params, Connection, OptionalExtension};

/// Desktop AI clients allowed to use the gateway. Only a SHA-256 of each token is stored.
pub struct ClientRegistry {
    conn: Mutex<Connection>,
}

fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

impl ClientRegistry {
    pub fn open(app_db: &Path) -> Result<Self, storage::StorageError> {
        Ok(Self { conn: Mutex::new(storage::open_app_db(app_db)?) })
    }

    /// Create or rotate a client's token. Returns the new token (shown to the user once).
    pub fn register(
        &self,
        client_id: &str,
        name: &str,
        harness: &str,
        model_label: Option<&str>,
    ) -> Result<String, storage::rusqlite::Error> {
        let token = ipc::Token::generate().as_str().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        self.conn.lock().unwrap().execute(
            "INSERT INTO desktop_clients(id, name, harness, model_label, token_hash, created_at) VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, harness=excluded.harness,
               model_label=excluded.model_label, token_hash=excluded.token_hash",
            params![client_id, name, harness, model_label, hash(&token), now],
        )?;
        Ok(token)
    }

    /// The client id owning `token`, if any.
    pub fn verify(&self, token: &str) -> Result<Option<String>, storage::rusqlite::Error> {
        self.conn
            .lock()
            .unwrap()
            .query_row("SELECT id FROM desktop_clients WHERE token_hash=?1", [hash(token)], |r| r.get(0))
            .optional()
    }
}
