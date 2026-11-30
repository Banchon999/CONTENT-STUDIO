import { describe, expect, it } from "vitest";
import Ajv2020 from "ajv/dist/2020";
import bundle from "../../../../packages/contracts/dist/bundle.schema.json";
import valid from "../../../../packages/contracts/fixtures/handoff_task.valid.json";
import invalidStatus from "../../../../packages/contracts/fixtures/handoff_task.invalid_status.json";
import opsValid from "../../../../packages/contracts/fixtures/edit_ops.valid.json";
import opsInvalid from "../../../../packages/contracts/fixtures/edit_ops.invalid.json";
import type { EditOp, HandoffTask } from "./contracts";

const ajv = new Ajv2020({ strict: false, allErrors: true });
ajv.addSchema(bundle);
const validateTask = ajv.getSchema("contracts://bundle#/$defs/HandoffTask")!;
const validateOp = ajv.getSchema("contracts://bundle#/$defs/EditOp")!;

describe("contracts", () => {
  it("accepts the valid handoff task and types it", () => {
    expect(validateTask(valid)).toBe(true);
    const task = valid as HandoffTask;
    expect(task.status).toBe("ready_for_handoff");
  });

  it("rejects the legacy 'ready' status", () => {
    expect(validateTask(invalidStatus)).toBe(false);
  });

  it("accepts valid edit ops and rejects unknown ops", () => {
    const ops = opsValid as EditOp[];
    expect(ops.every((op) => validateOp(op))).toBe(true);
    expect(validateOp(opsInvalid[0])).toBe(false);
  });
});
