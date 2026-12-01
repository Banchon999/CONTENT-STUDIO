use storage::{open_app_db, open_project_db};

#[test]
fn project_db_runs_migrations_once_and_enables_wal_and_fks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.db");
    {
        let conn = open_project_db(&path).unwrap();
        let mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
        assert_eq!(mode, "wal");
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1);
        for table in ["project_meta", "assets", "handoff_tasks", "handoff_events", "jobs", "job_attempts", "sync_points"] {
            let n: i64 = conn
                .query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [table], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 1, "missing table {table}");
        }
    }
    let first: i64 = open_project_db(&path).unwrap().query_row("SELECT count(*) FROM schema_migrations", [], |r| r.get(0)).unwrap();
    let conn = open_project_db(&path).unwrap();
    let versions: i64 = conn.query_row("SELECT count(*) FROM schema_migrations", [], |r| r.get(0)).unwrap();
    assert!(first >= 2, "all project migrations applied");
    assert_eq!(versions, first, "migrations must not re-run on reopen");
}

#[test]
fn app_db_has_core_tables() {
    let dir = tempfile::tempdir().unwrap();
    let conn = open_app_db(&dir.path().join("app.db")).unwrap();
    for table in ["settings", "machine_profile", "recent_projects", "desktop_clients", "audit_logs"] {
        let n: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [table], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "missing table {table}");
    }
}

#[test]
fn app_db_has_job_tables() {
    let dir = tempfile::tempdir().unwrap();
    let conn = open_app_db(&dir.path().join("app.db")).unwrap();
    for table in ["jobs", "job_attempts"] {
        let n: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [table], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "missing table {table}");
    }
}
