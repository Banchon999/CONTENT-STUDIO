use contracts::{EditOp, HandoffStatus, HandoffTask};
use serde_json::Value;

const VALID: &str = include_str!("../../../packages/contracts/fixtures/handoff_task.valid.json");
const INVALID_STATUS: &str =
    include_str!("../../../packages/contracts/fixtures/handoff_task.invalid_status.json");
const OPS_VALID: &str = include_str!("../../../packages/contracts/fixtures/edit_ops.valid.json");
const OPS_INVALID: &str = include_str!("../../../packages/contracts/fixtures/edit_ops.invalid.json");

#[test]
fn valid_handoff_task_roundtrips_semantically() {
    let task: HandoffTask = serde_json::from_str(VALID).expect("valid fixture must parse");
    assert_eq!(task.status, HandoffStatus::ReadyForHandoff);
    let back = serde_json::to_value(&task).unwrap();
    let original: Value = serde_json::from_str(VALID).unwrap();
    assert_eq!(back, original);
}

#[test]
fn legacy_ready_status_is_rejected() {
    assert!(serde_json::from_str::<HandoffTask>(INVALID_STATUS).is_err());
}

#[test]
fn malformed_ulid_is_rejected() {
    let bad = VALID.replace("01JDQ8Z3K4M5N6P7Q8R9S0T1V2", "not-a-ulid");
    assert!(serde_json::from_str::<HandoffTask>(&bad).is_err());
}

#[test]
fn edit_ops_roundtrip_and_unknown_op_rejected() {
    let ops: Vec<EditOp> = serde_json::from_str(OPS_VALID).expect("valid ops parse");
    assert_eq!(ops.len(), 5);
    let back = serde_json::to_value(&ops).unwrap();
    let original: Value = serde_json::from_str(OPS_VALID).unwrap();
    assert_eq!(back, original);
    assert!(serde_json::from_str::<Vec<EditOp>>(OPS_INVALID).is_err());
}
