//! Capability grants for agents, desktop AI clients and plugins, with an audit trail.
//!
//! Scopes are `:`-separated, e.g. `project:<id>:read`. A grant pattern segment `*` matches exactly one
//! segment; a trailing `**` matches the rest. The user is always allowed. Anything else needs a
//! matching grant, and scopes ending in `delete` additionally need the user's approval.
use std::path::Path;
use std::sync::Mutex;

use storage::rusqlite::{params, Connection};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Principal {
    User,
    Agent(String),
    Client(String),
    Plugin(String),
}

impl Principal {
    pub fn key(&self) -> String {
        match self {
            Principal::User => "user".into(),
            Principal::Agent(id) => format!("agent:{id}"),
            Principal::Client(id) => format!("client:{id}"),
            Principal::Plugin(id) => format!("plugin:{id}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
    NeedsApproval,
}

impl Decision {
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Allow => "allow",
            Decision::Deny => "deny",
            Decision::NeedsApproval => "needs_approval",
        }
    }
}

/// Does `pattern` cover `scope`?
pub fn matches(pattern: &str, scope: &str) -> bool {
    let pat: Vec<&str> = pattern.split(':').collect();
    let seg: Vec<&str> = scope.split(':').collect();
    for (i, p) in pat.iter().enumerate() {
        if *p == "**" && i == pat.len() - 1 {
            return seg.len() > i;
        }
        match seg.get(i) {
            Some(s) if *p == "*" || p == s => {}
            _ => return false,
        }
    }
    pat.len() == seg.len()
}

pub struct Policy {
    conn: Mutex<Connection>,
}

impl Policy {
    /// `conn` is app.db with migrations applied.
    pub fn new(conn: Connection) -> Self {
        Self { conn: Mutex::new(conn) }
    }

    pub fn open(app_db: &Path) -> Result<Self, storage::StorageError> {
        Ok(Self::new(storage::open_app_db(app_db)?))
    }

    pub fn grant(&self, p: &Principal, pattern: &str) -> Result<(), storage::rusqlite::Error> {
        self.conn.lock().unwrap().execute(
            "INSERT OR IGNORE INTO grants(principal, scope_pattern, created_at) VALUES (?1, ?2, ?3)",
            params![p.key(), pattern, chrono::Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn revoke(&self, p: &Principal, pattern: &str) -> Result<(), storage::rusqlite::Error> {
        self.conn
            .lock()
            .unwrap()
            .execute("DELETE FROM grants WHERE principal=?1 AND scope_pattern=?2", params![p.key(), pattern])?;
        Ok(())
    }

    /// Fails closed: a database error is a denial.
    pub fn check(&self, p: &Principal, scope: &str) -> Decision {
        if *p == Principal::User {
            return Decision::Allow;
        }
        let granted = (|| -> Result<bool, storage::rusqlite::Error> {
            let db = self.conn.lock().unwrap();
            let mut st = db.prepare_cached("SELECT scope_pattern FROM grants WHERE principal=?1")?;
            let pats = st.query_map([p.key()], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
            Ok(pats.iter().any(|pat| matches(pat, scope)))
        })()
        .unwrap_or(false);
        match (granted, scope.rsplit(':').next() == Some("delete")) {
            (false, _) => Decision::Deny,
            (true, true) => Decision::NeedsApproval,
            (true, false) => Decision::Allow,
        }
    }

    /// [`check`](Self::check), then append an `audit_logs` row. If the audit row cannot be written the
    /// action is denied: nothing an agent does may go unrecorded.
    pub fn check_and_audit(&self, p: &Principal, scope: &str, action: &str) -> Decision {
        let d = self.check(p, scope);
        let data = serde_json::json!({"scope": scope, "decision": d.as_str()}).to_string();
        let written = self.conn.lock().unwrap().execute(
            "INSERT INTO audit_logs(at, actor, action, data) VALUES (?1, ?2, ?3, ?4)",
            params![chrono::Utc::now().to_rfc3339(), p.key(), action, data],
        );
        if written.is_err() {
            return Decision::Deny;
        }
        d
    }
}
