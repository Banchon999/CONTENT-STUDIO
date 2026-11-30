import json
import os
import socket
import struct
import subprocess
import sys
import tempfile
import threading

import pytest

from ai_worker.handlers import BUILTIN_HANDLERS
from ai_worker.rpc.client import RpcClient, RpcRemoteError
from ai_worker.rpc.lease_loop import JobFailed, run_worker

posix_only = pytest.mark.skipif(not hasattr(socket, "AF_UNIX") or os.name == "nt", reason="fake server uses AF_UNIX")


def _send(conn, obj):
    body = json.dumps(obj).encode()
    conn.sendall(struct.pack("<I", len(body)) + body)


def _recv(conn):
    head = b""
    while len(head) < 4:
        chunk = conn.recv(4 - len(head))
        if not chunk:
            return None
        head += chunk
    (n,) = struct.unpack("<I", head)
    body = b""
    while len(body) < n:
        body += conn.recv(n - len(body))
    return json.loads(body)


class FakeCore:
    """Minimal stand-in for Rust Core's RPC server."""

    def __init__(self, jobs):
        self.path = os.path.join(tempfile.mkdtemp(), "core.sock")
        self.jobs = list(jobs)
        self.calls = []
        self.done = threading.Event()
        self.srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.srv.bind(self.path)
        self.srv.listen(1)
        threading.Thread(target=self._serve, daemon=True).start()

    def _serve(self):
        conn, _ = self.srv.accept()
        while (msg := _recv(conn)) is not None:
            self.calls.append(msg)
            m, rid = msg["method"], msg["id"]
            if m == "hello":
                _send(conn, {"jsonrpc": "2.0", "id": rid, "result": {"ok": True}})
            elif m == "job.lease":
                job = self.jobs.pop(0) if self.jobs else None
                _send(conn, {"jsonrpc": "2.0", "id": rid, "result": job})
            elif m in ("job.complete", "job.fail"):
                _send(conn, {"jsonrpc": "2.0", "id": rid, "result": {"ok": True}})
                if not self.jobs:
                    self.done.set()
            elif m == "job.heartbeat":
                _send(conn, {"jsonrpc": "2.0", "id": rid, "result": {"ok": True}})
            else:
                _send(conn, {"jsonrpc": "2.0", "id": rid, "error": {"code": -32601, "message": "no such method"}})


@posix_only
def test_worker_says_hello_first_then_completes_echo_job():
    core = FakeCore([{"id": "J1", "pool": "llm", "attempt": 1, "payload": {"kind": "echo", "text": "สวัสดี"}}])
    client = RpcClient.connect(core.path)
    client.hello(token="tok", contract_version="1.0", peer_id="w1")
    stop = threading.Event()
    t = threading.Thread(target=run_worker, args=(client, ["llm"], BUILTIN_HANDLERS), kwargs={"stop": stop, "idle_sleep": 0.01})
    t.start()
    assert core.done.wait(5)
    stop.set()
    t.join(5)
    assert core.calls[0]["method"] == "hello"
    assert core.calls[0]["params"] == {"token": "tok", "contract_version": "1.0", "peer_id": "w1"}
    complete = next(c for c in core.calls if c["method"] == "job.complete")
    assert complete["params"] == {"job_id": "J1", "result": {"text": "สวัสดี"}}


@posix_only
def test_permanent_handler_failure_is_reported_not_retried():
    def boom(_payload):
        raise JobFailed("quota exhausted", retryable=False)

    core = FakeCore([{"id": "J2", "pool": "tts", "attempt": 1, "payload": {"kind": "boom"}}])
    client = RpcClient.connect(core.path)
    client.hello(token="t", contract_version="1.0", peer_id="w")
    stop = threading.Event()
    t = threading.Thread(target=run_worker, args=(client, ["tts"], {"boom": boom}), kwargs={"stop": stop, "idle_sleep": 0.01})
    t.start()
    assert core.done.wait(5)
    stop.set()
    t.join(5)
    fail = next(c for c in core.calls if c["method"] == "job.fail")
    assert fail["params"] == {"job_id": "J2", "message": "quota exhausted", "retryable": False}


@posix_only
def test_remote_error_raises():
    core = FakeCore([])
    client = RpcClient.connect(core.path)
    with pytest.raises(RpcRemoteError) as e:
        client.call("nope", {})
    assert e.value.code == -32601


def test_worker_package_never_imports_sqlite3():
    code = (
        "import importlib, pkgutil, sys, ai_worker\n"
        "[importlib.import_module(m.name) for m in pkgutil.walk_packages(ai_worker.__path__, 'ai_worker.')]\n"
        "print('sqlite3' in sys.modules)"
    )
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True)
    assert out.stdout.strip() == "False"


class LeaseLosingCore(FakeCore):
    """Answers lease-lost to heartbeat/complete for the first job, then serves a second job normally."""

    def _serve(self):
        conn, _ = self.srv.accept()
        lost_once = False
        while (msg := _recv(conn)) is not None:
            self.calls.append(msg)
            m, rid = msg["method"], msg["id"]
            if m == "hello":
                _send(conn, {"jsonrpc": "2.0", "id": rid, "result": {"ok": True}})
            elif m == "job.lease":
                job = self.jobs.pop(0) if self.jobs else None
                _send(conn, {"jsonrpc": "2.0", "id": rid, "result": job})
            elif m in ("job.heartbeat", "job.complete", "job.fail") and not lost_once:
                lost_once = True
                _send(conn, {"jsonrpc": "2.0", "id": rid, "error": {"code": -32010, "message": "lease lost"}})
            else:
                _send(conn, {"jsonrpc": "2.0", "id": rid, "result": {"ok": True}})
                if m in ("job.complete", "job.fail") and not self.jobs:
                    self.done.set()


@posix_only
def test_lease_loss_and_bad_payload_do_not_kill_the_worker():
    core = LeaseLosingCore([
        {"id": "J1", "pool": "llm", "attempt": 1, "payload": {"kind": "echo", "text": "a"}},
        {"id": "J2", "pool": "llm", "attempt": 1, "payload": ["not", "a", "dict"]},
        {"id": "J3", "pool": "llm", "attempt": 1, "payload": {"kind": "echo", "text": "c"}},
    ])
    client = RpcClient.connect(core.path)
    client.hello(token="t", contract_version="1.0", peer_id="w")
    stop = threading.Event()
    t = threading.Thread(target=run_worker, args=(client, ["llm"], BUILTIN_HANDLERS), kwargs={"stop": stop, "idle_sleep": 0.01})
    t.start()
    assert core.done.wait(5), [c["method"] for c in core.calls]
    stop.set()
    t.join(5)
    assert not t.is_alive()
    done = [c["params"]["job_id"] for c in core.calls if c["method"] in ("job.complete", "job.fail")]
    assert done[-1] == "J3"
    bad = next(c for c in core.calls if c["method"] == "job.fail" and c["params"]["job_id"] == "J2")
    assert bad["params"]["retryable"] is False
