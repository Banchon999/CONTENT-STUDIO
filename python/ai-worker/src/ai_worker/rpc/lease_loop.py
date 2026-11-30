"""Worker loop: lease a job, run its handler, heartbeat while it runs, then complete or fail it."""

from __future__ import annotations

import threading
from collections.abc import Callable, Mapping
from typing import Any

from .client import RpcClient, RpcRemoteError

LEASE_LOST = -32010

Handler = Callable[[dict[str, Any]], dict[str, Any]]


class JobFailed(Exception):
    """Raised by handlers. `retryable=False` for permanent failures such as exhausted credit."""

    def __init__(self, message: str, retryable: bool):
        super().__init__(message)
        self.message = message
        self.retryable = retryable


def _run_one(client: RpcClient, job: dict[str, Any], handlers: Mapping[str, Handler], lease_secs: int) -> None:
    job_id = job["id"]
    if not isinstance(job.get("payload"), dict):
        client.call("job.fail", {"job_id": job_id, "message": "invalid job payload (not an object)", "retryable": False})
        return
    kind = job["payload"].get("kind")
    handler = handlers.get(kind)
    if handler is None:
        client.call("job.fail", {"job_id": job_id, "message": f"unknown job kind: {kind}", "retryable": False})
        return

    outcome: dict[str, Any] = {}

    def target() -> None:
        try:
            outcome["result"] = handler(job["payload"])
        except JobFailed as e:
            outcome["error"] = (e.message, e.retryable)
        except Exception as e:  # unknown errors are not retried: a paid call may already have happened
            outcome["error"] = (f"{type(e).__name__}: {e}", False)

    t = threading.Thread(target=target, daemon=True)
    t.start()
    interval = max(lease_secs / 3, 0.05)
    while t.join(interval) is None and t.is_alive():
        client.call("job.heartbeat", {"job_id": job_id, "lease_secs": lease_secs})
    if "error" in outcome:
        message, retryable = outcome["error"]
        client.call("job.fail", {"job_id": job_id, "message": message, "retryable": retryable})
    else:
        client.call("job.complete", {"job_id": job_id, "result": outcome.get("result")})


def run_worker(
    client: RpcClient,
    pools: list[str],
    handlers: Mapping[str, Handler],
    *,
    lease_secs: int = 30,
    idle_sleep: float = 0.2,
    stop: threading.Event | None = None,
) -> None:
    stop = stop or threading.Event()
    while not stop.is_set():
        got_work = False
        for pool in pools:
            job = client.call("job.lease", {"pool": pool, "lease_secs": lease_secs})
            if job:
                got_work = True
                try:
                    _run_one(client, job, handlers, lease_secs)
                except RpcRemoteError as e:
                    if e.code != LEASE_LOST:
                        raise
                    # The job was handed to another worker (e.g. after the machine slept); drop our result.
        if not got_work:
            stop.wait(idle_sleep)
