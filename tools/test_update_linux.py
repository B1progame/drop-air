"""Linux self-update check: runs a copy of the program against a fake GitHub release list.

    python3 tools/test_update_linux.py path/to/DropAir

The fake release contains a tiny shell script named DropAir. After "update" the copy must be
that script (the update replaced the running program) and the script must have been started.
"""
import hashlib
import http.client
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

program = Path(sys.argv[1]).resolve()
work = Path(tempfile.mkdtemp(prefix="dropair-update-"))
marker = work / "started"
script = f"#!/bin/sh\necho started > '{marker}'\nsleep 1\n".encode()
buffer = io.BytesIO()
with tarfile.open(fileobj=buffer, mode="w:gz") as tar:
    info = tarfile.TarInfo("DropAir-linux-x86_64-99.0.0/DropAir")
    info.size, info.mode = len(script), 0o755
    tar.addfile(info, io.BytesIO(script))
archive = buffer.getvalue()
digest = hashlib.sha256(archive).hexdigest()
FAKE_PORT = 8771


class Fake(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path.startswith("/releases"):
            body = json.dumps([{
                "tag_name": "99.0.0",
                "assets": [{"name": "DropAir-linux-x86_64-99.0.0.tar.gz", "size": len(archive), "digest": f"sha256:{digest}",
                            "browser_download_url": f"http://127.0.0.1:{FAKE_PORT}/a.tar.gz"}],
            }]).encode()
        else:
            body = archive
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


fake = HTTPServer(("127.0.0.1", FAKE_PORT), Fake)
threading.Thread(target=fake.serve_forever, daemon=True).start()

copy = work / "DropAir"
shutil.copy(program, copy)
PORT = 8772
env = {**os.environ, "DROP_AIR_DATA_DIR": str(work / "data"), "PORT": str(PORT), "DROP_AIR_NO_DISCOVERY": "1",
       "DROP_AIR_RELEASES_URL": f"http://127.0.0.1:{FAKE_PORT}/releases"}
server = subprocess.Popen([str(copy), "--headless"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
failures = []


def call(method, path):
    connection = http.client.HTTPConnection("127.0.0.1", PORT, timeout=20)
    connection.request(method, path, headers={"Host": f"127.0.0.1:{PORT}"})
    response = connection.getresponse()
    return response.status, json.loads(response.read() or b"{}")


def check(name, ok, detail=""):
    print(("ok   " if ok else "FAIL ") + name, "" if ok else f" -> {detail}")
    if not ok:
        failures.append(name)


try:
    for _ in range(50):
        try:
            call("GET", "/api/admin/update")
            break
        except OSError:
            time.sleep(0.2)
    status, info = call("GET", "/api/admin/update")
    check("a newer release is found", status == 200 and info["update_available"], info)
    status, _ = call("POST", "/api/admin/update")
    check("update starts", status == 200, status)
    for _ in range(100):
        if copy.read_bytes() == script:
            break
        time.sleep(0.2)
    check("the program was replaced", copy.read_bytes() == script)
    check("the program is executable", os.access(copy, os.X_OK))
    for _ in range(100):
        if marker.exists():
            break
        time.sleep(0.2)
    check("the new version was started", marker.exists())
finally:
    server.kill()
    fake.shutdown()
    shutil.rmtree(work, ignore_errors=True)

print("\nupdate: " + ("ALL PASSED" if not failures else f"{len(failures)} FAILED"))
sys.exit(1 if failures else 0)
