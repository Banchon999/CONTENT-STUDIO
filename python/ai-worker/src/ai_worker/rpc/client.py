"""Length-prefixed JSON-RPC 2.0 client. Frame = u32 little-endian length + UTF-8 JSON."""

from __future__ import annotations

import json
import os
import socket
import struct
import threading
from typing import Any

MAX_FRAME_BYTES = 16 * 1024 * 1024


class RpcRemoteError(Exception):
    def __init__(self, code: int, message: str, data: Any = None):
        super().__init__(f"{code}: {message}")
        self.code = code
        self.message = message
        self.data = data


class RpcClosed(Exception):
    pass


class _PipeIO:
    """Windows named pipe opened as a binary file."""

    def __init__(self, path: str):
        self._f = open(path, "r+b", buffering=0)  # noqa: SIM115

    def send(self, data: bytes) -> None:
        self._f.write(data)

    def recv_exact(self, n: int) -> bytes:
        buf = b""
        while len(buf) < n:
            chunk = self._f.read(n - len(buf))
            if not chunk:
                raise RpcClosed()
            buf += chunk
        return buf

    def close(self) -> None:
        self._f.close()


class _SocketIO:
    def __init__(self, path: str):
        self._s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self._s.connect(path)

    def send(self, data: bytes) -> None:
        self._s.sendall(data)

    def recv_exact(self, n: int) -> bytes:
        buf = b""
        while len(buf) < n:
            chunk = self._s.recv(n - len(buf))
            if not chunk:
                raise RpcClosed()
            buf += chunk
        return buf

    def close(self) -> None:
        self._s.close()


class RpcClient:
    """Thread-safe: one request/response pair at a time."""

    def __init__(self, io: _PipeIO | _SocketIO):
        self._io = io
        self._lock = threading.Lock()
        self._next_id = 1

    @classmethod
    def connect(cls, address: str) -> RpcClient:
        io = _PipeIO(address) if os.name == "nt" else _SocketIO(address)
        return cls(io)

    def call(self, method: str, params: dict[str, Any]) -> Any:
        with self._lock:
            rid = self._next_id
            self._next_id += 1
            body = json.dumps({"jsonrpc": "2.0", "id": rid, "method": method, "params": params}).encode("utf-8")
            self._io.send(struct.pack("<I", len(body)) + body)
            (n,) = struct.unpack("<I", self._io.recv_exact(4))
            if n > MAX_FRAME_BYTES:
                raise RpcClosed(f"frame too large: {n}")
            reply = json.loads(self._io.recv_exact(n))
        if "error" in reply:
            err = reply["error"]
            raise RpcRemoteError(err.get("code", -32000), err.get("message", ""), err.get("data"))
        return reply.get("result")

    def hello(self, token: str, contract_version: str, peer_id: str) -> None:
        self.call("hello", {"token": token, "contract_version": contract_version, "peer_id": peer_id})

    def close(self) -> None:
        self._io.close()
