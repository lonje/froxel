# SPDX-License-Identifier: MIT
"""One request per connection. No Unreal calls on the worker thread."""
import json
import os
from pathlib import Path
import secrets
import socket
import struct
import tempfile

LIMIT = 65536


def session_path(settings):
    explicit = settings.get("session") or os.environ.get("FROXEL_SESSION")
    if explicit:
        return Path(explicit).expanduser()
    candidates = []
    for path in Path(tempfile.gettempdir()).glob("froxel-bridge-*/session.json"):
        if path.is_symlink() or path.parent.is_symlink() or not path.is_file():
            continue
        if hasattr(os, "getuid") and path.stat().st_uid != os.getuid():
            continue
        candidates.append(path)
    if len(candidates) != 1:
        raise ValueError("Start one Froxel bridge or set the session path in Edit Parameters.")
    return candidates[0]


def request(path, op, values=None):
    session = json.loads(path.read_text(encoding="utf-8"))
    port = session.get("port")
    token = session.get("token")
    if (session.get("v") != 1 or session.get("host") != "127.0.0.1"
            or type(port) is not int or not 0 < port < 65536
            or not isinstance(token, str) or not token
            or not session.get("root") or Path(session["root"]).resolve() != path.resolve().parent):
        raise ValueError("Choose the original Froxel session.json.")
    body = dict(v=1, id=secrets.randbits(52), token=token, op=op)
    if op == "evaluate":
        if not isinstance(values, dict):
            raise ValueError("values must be a JSON object")
        body["values"] = values
    data = json.dumps(body, allow_nan=False, separators=(",", ":")).encode()
    if len(data) > LIMIT:
        raise ValueError("Parameters exceed 64 KiB.")
    with socket.create_connection(("127.0.0.1", port), timeout=5) as conn:
        conn.sendall(data + b"\n")
        conn.settimeout(370)
        with conn.makefile("rb") as stream:
            line = stream.readline(LIMIT + 1)
    if not line.endswith(b"\n"):
        raise ValueError("Oversized or incomplete Froxel reply.")
    reply = json.loads(line)
    if reply.get("op") == "error":
        raise ValueError(reply["message"])
    expected = {"describe": "schema", "status": "status"}.get(op, "result")
    if reply.get("v") != 1 or reply.get("id") != body["id"] or reply.get("op") != expected:
        raise ValueError("Unexpected Froxel reply.")
    if expected == "result":
        file = Path(reply["path"])
        if (file.is_symlink() or file.resolve().parent != path.resolve().parent
                or file.suffix != ".glb" or not file.is_file()):
            raise ValueError("Invalid Froxel export path.")
        with file.open("rb") as f:
            if f.read(12) != struct.pack("<4sII", b"glTF", 2, file.stat().st_size):
                raise ValueError("Invalid glTF binary.")
        return file
    return reply
