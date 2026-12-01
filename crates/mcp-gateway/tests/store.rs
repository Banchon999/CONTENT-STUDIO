use mcp_gateway::{HandoffError, HandoffStore};
use serde_json::{json, Value};

fn store(t: &tempfile::TempDir) -> (HandoffStore, String, String) {
    let s = HandoffStore::open(&t.path().join("project.db")).unwrap();
    let task: Value = serde_json::from_str(include_str!("../../../packages/contracts/fixtures/handoff_task.valid.json")).unwrap();
    s.insert_task(&task).unwrap();
    let id = task["task_id"].as_str().unwrap().to_string();
    let client = task["to"]["id"].as_str().unwrap().to_string();
    (s, id, client)
}

fn good() -> Value {
    json!({"schema_version": "1.0", "title": "ทดสอบ", "hook": "รู้ไหมว่า…", "scenes": [{"index": 1, "narration": "ฉากแรก", "visual": "ภาพเมือง"}]})
}

fn events(t: &tempfile::TempDir, id: &str) -> Vec<String> {
    let conn = storage::open_project_db(&t.path().join("project.db")).unwrap();
    let mut st = conn.prepare("SELECT event FROM handoff_events WHERE task_id=?1 ORDER BY id").unwrap();
    st.query_map([id], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

#[test]
fn claim_and_submit_are_idempotent_for_the_same_client() {
    let t = tempfile::tempdir().unwrap();
    let (s, id, me) = store(&t);
    s.claim(&id, &me).unwrap();
    s.claim(&id, &me).expect("a retried claim by the same client succeeds");
    s.submit_result(&id, &me, &good()).unwrap();
    s.submit_result(&id, &me, &good()).expect("a retried identical submit succeeds");
    assert_eq!(s.status(&id).unwrap(), "submitted");
    assert_eq!(events(&t, &id), vec!["created", "claimed", "submitted"], "retries add no events");
    let mut other = good();
    other["title"] = json!("อีกแบบ");
    assert!(matches!(s.submit_result(&id, &me, &other), Err(HandoffError::AlreadySubmitted)));
    assert!(matches!(s.claim(&id, &me), Err(HandoffError::NotClaimable(_))), "a submitted task cannot be claimed again");
}
