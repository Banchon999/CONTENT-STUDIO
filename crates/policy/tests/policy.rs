use policy::{Decision, Policy, Principal};
use serde_json::Value;

fn policy(t: &tempfile::TempDir) -> Policy {
    Policy::new(storage::open_app_db(&t.path().join("app.db")).unwrap())
}

#[test]
fn principal_keys() {
    assert_eq!(Principal::User.key(), "user");
    assert_eq!(Principal::Agent("a1".into()).key(), "agent:a1");
    assert_eq!(Principal::Client("claude_code".into()).key(), "client:claude_code");
    assert_eq!(Principal::Plugin("p".into()).key(), "plugin:p");
}

#[test]
fn user_is_always_allowed() {
    let t = tempfile::tempdir().unwrap();
    let p = policy(&t);
    assert_eq!(p.check(&Principal::User, "project:X:asset:delete"), Decision::Allow);
}

#[test]
fn default_is_deny() {
    let t = tempfile::tempdir().unwrap();
    let p = policy(&t);
    assert_eq!(p.check(&Principal::Client("c".into()), "project:X:read"), Decision::Deny);
}

#[test]
fn star_matches_one_segment_double_star_matches_rest() {
    let t = tempfile::tempdir().unwrap();
    let p = policy(&t);
    let c = Principal::Client("c".into());
    p.grant(&c, "project:*:read").unwrap();
    assert_eq!(p.check(&c, "project:A:read"), Decision::Allow);
    assert_eq!(p.check(&c, "project:A:handoff"), Decision::Deny);
    assert_eq!(p.check(&c, "project:A:sub:read"), Decision::Deny, "* is one segment");
    let a = Principal::Agent("a".into());
    p.grant(&a, "project:B:**").unwrap();
    assert_eq!(p.check(&a, "project:B:timeline:edit"), Decision::Allow);
    assert_eq!(p.check(&a, "project:B:read"), Decision::Allow);
    assert_eq!(p.check(&a, "project:C:read"), Decision::Deny);
    assert_eq!(p.check(&c, "project:A:read"), Decision::Allow, "grants are per principal");
    assert_eq!(p.check(&Principal::Agent("c".into()), "project:A:read"), Decision::Deny);
}

#[test]
fn delete_needs_approval_even_with_grant() {
    let t = tempfile::tempdir().unwrap();
    let p = policy(&t);
    let a = Principal::Agent("a".into());
    p.grant(&a, "project:B:**").unwrap();
    assert_eq!(p.check(&a, "project:B:asset:delete"), Decision::NeedsApproval);
    assert_eq!(p.check(&a, "project:C:asset:delete"), Decision::Deny, "no grant → deny, not approval");
}

#[test]
fn revoke_removes_access() {
    let t = tempfile::tempdir().unwrap();
    let p = policy(&t);
    let c = Principal::Client("c".into());
    p.grant(&c, "project:A:read").unwrap();
    p.grant(&c, "project:A:read").unwrap(); // idempotent
    p.revoke(&c, "project:A:read").unwrap();
    assert_eq!(p.check(&c, "project:A:read"), Decision::Deny);
}

#[test]
fn every_check_is_audited() {
    let t = tempfile::tempdir().unwrap();
    let p = policy(&t);
    let c = Principal::Client("c".into());
    p.grant(&c, "project:A:read").unwrap();
    assert_eq!(p.check_and_audit(&c, "project:A:read", "project.list"), Decision::Allow);
    assert_eq!(p.check_and_audit(&c, "project:Z:handoff", "handoff.claim_task"), Decision::Deny);
    drop(p);
    let conn = storage::open_app_db(&t.path().join("app.db")).unwrap();
    let mut st = conn.prepare("SELECT actor, action, data FROM audit_logs ORDER BY id").unwrap();
    let rows: Vec<(String, String, String)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[1].0.as_str(), rows[1].1.as_str()), ("client:c", "handoff.claim_task"));
    let data: Value = serde_json::from_str(&rows[1].2).unwrap();
    assert_eq!((data["scope"].as_str(), data["decision"].as_str()), (Some("project:Z:handoff"), Some("deny")));
}
