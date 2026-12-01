//! SQLite access for app.db and project.db. Rust Core is the only writer of both.
use std::path::Path;

use rusqlite::Connection;

pub use rusqlite;

const PROJECT_MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../../../migrations/project/0001_init.sql")),
    (2, include_str!("../../../migrations/project/0002_timeline.sql")),
    (3, include_str!("../../../migrations/project/0003_asset_media.sql")),
];
const APP_MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../../../migrations/app/0001_init.sql")),
    (2, include_str!("../../../migrations/app/0002_jobs.sql")),
    (3, include_str!("../../../migrations/app/0003_grants.sql")),
];

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
}

fn open(path: &Path, migrations: &[(i64, &str)]) -> Result<Connection, StorageError> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    migrate(&mut conn, migrations)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection, migrations: &[(i64, &str)]) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')))",
    )?;
    for (version, sql) in migrations {
        let done: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=?1)", [version], |r| r.get(0))?;
        if done {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute("INSERT INTO schema_migrations(version) VALUES (?1)", [version])?;
        tx.commit()?;
    }
    Ok(())
}

pub fn open_project_db(path: &Path) -> Result<Connection, StorageError> {
    let conn = open(path, PROJECT_MIGRATIONS)?;
    // A committed edit must survive power loss, not only a process crash.
    conn.pragma_update(None, "synchronous", "FULL")?;
    Ok(conn)
}

pub fn open_app_db(path: &Path) -> Result<Connection, StorageError> {
    open(path, APP_MIGRATIONS)
}

/// Fold the WAL back into the main file and leave a single self-contained db file.
pub fn checkpoint_and_close(conn: Connection) -> Result<(), StorageError> {
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    conn.pragma_update(None, "journal_mode", "DELETE")?;
    conn.close().map_err(|(_, e)| StorageError::Sqlite(e))
}
