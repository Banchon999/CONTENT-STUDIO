"""Entry point spawned by Rust Core.

stdin line 1: auth token (never passed on the command line).
env: ACS_IPC_ADDRESS, ACS_WORKER_ID, ACS_POOLS (comma separated), ACS_LEASE_SECS.
"""

from __future__ import annotations

import os
import sys

from .handlers import BUILTIN_HANDLERS
from .rpc.client import RpcClient
from .rpc.lease_loop import run_worker

CONTRACT_VERSION = "1.0"


def main() -> int:
    token = sys.stdin.readline().strip()
    client = RpcClient.connect(os.environ["ACS_IPC_ADDRESS"])
    client.hello(token=token, contract_version=CONTRACT_VERSION, peer_id=os.environ.get("ACS_WORKER_ID", "worker"))
    pools = [p for p in os.environ.get("ACS_POOLS", "llm").split(",") if p]
    print("ai_worker: ready", flush=True)
    run_worker(client, pools, BUILTIN_HANDLERS, lease_secs=int(os.environ.get("ACS_LEASE_SECS", "30")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
