import json
from pathlib import Path

import pytest
from pydantic import TypeAdapter, ValidationError

from ai_worker.contracts import EditOp, HandoffStatus, HandoffTask

FIX = Path(__file__).resolve().parents[3] / "packages" / "contracts" / "fixtures"


def _load(name: str):
    return json.loads((FIX / name).read_text(encoding="utf-8"))


def test_valid_handoff_task_roundtrips_semantically():
    raw = _load("handoff_task.valid.json")
    task = HandoffTask.model_validate(raw)
    assert task.status == HandoffStatus.ready_for_handoff
    assert task.model_dump(mode="json", by_alias=True) == raw


def test_legacy_ready_status_is_rejected():
    with pytest.raises(ValidationError):
        HandoffTask.model_validate(_load("handoff_task.invalid_status.json"))


def test_malformed_ulid_is_rejected():
    raw = _load("handoff_task.valid.json")
    raw["task_id"] = "not-a-ulid"
    with pytest.raises(ValidationError):
        HandoffTask.model_validate(raw)


def test_edit_ops_roundtrip_and_unknown_op_rejected():
    adapter = TypeAdapter(list[EditOp])
    raw = _load("edit_ops.valid.json")
    ops = adapter.validate_python(raw)
    assert adapter.dump_python(ops, mode="json", by_alias=True) == raw
    with pytest.raises(ValidationError):
        adapter.validate_python(_load("edit_ops.invalid.json"))
