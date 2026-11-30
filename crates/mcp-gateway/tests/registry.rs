use mcp_gateway::ClientRegistry;

#[test]
fn tokens_are_verified_and_only_their_hash_is_stored() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("app.db");
    let reg = ClientRegistry::open(&db).unwrap();
    let token = reg.register("claude_code", "Claude Code", "claude_code", None).unwrap();
    assert_eq!(reg.verify(&token).unwrap().as_deref(), Some("claude_code"));
    assert_eq!(reg.verify("not-a-token").unwrap(), None);
    let conn = storage::open_app_db(&db).unwrap();
    let stored: String = conn.query_row("SELECT token_hash FROM desktop_clients", [], |r| r.get(0)).unwrap();
    assert_ne!(stored, token);
    assert_eq!(stored.len(), 64);
}

#[test]
fn re_registering_rotates_the_token() {
    let dir = tempfile::tempdir().unwrap();
    let reg = ClientRegistry::open(&dir.path().join("app.db")).unwrap();
    let old = reg.register("opencode", "OpenCode", "opencode", Some("deepseek")).unwrap();
    let new = reg.register("opencode", "OpenCode", "opencode", Some("deepseek")).unwrap();
    assert_eq!(reg.verify(&old).unwrap(), None);
    assert_eq!(reg.verify(&new).unwrap().as_deref(), Some("opencode"));
}
