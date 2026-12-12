"""Windows portable update against a fake release list.

    python tools/test_update_windows.py path/to/DropAir-portable.zip
"""
import hashlib
import http.client
import io
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

FAKE_PORT, PORT = 8774, 8775
work = Path(tempfile.mkdtemp(prefix="dropair-winupdate-"))
zipfile.ZipFile(sys.argv[1]).extractall(work)
program = work / "DropAir.exe"
newer = program.read_bytes() + b"newer build"
buffer = io.BytesIO()
with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
    archive.writestr("DropAir.exe", newer)
data = buffer.getvalue()
failures = []


class Fake(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body = data
        if self.path.startswith("/releases"):
            name = "DropAir-99.0.0-portable.zip"
            body = json.dumps([{"tag_name": "99.0.0", "assets": [
                {"name": name, "size": len(data), "state": "uploaded", "digest": "sha256:" + hashlib.sha256(data).hexdigest(),
                 "browser_download_url": f"http://127.0.0.1:{FAKE_PORT}/{name}"}]}]).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


fake = ThreadingHTTPServer(("127.0.0.1", FAKE_PORT), Fake)
threading.Thread(target=fake.serve_forever, daemon=True).start()


def call(method, path):
    connection = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    connection.request(method, path, headers={"Host": f"127.0.0.1:{PORT}"})
    response = connection.getresponse()
    result = response.status, json.loads(response.read() or b"{}")
    connection.close()
    return result


def check(name, ok, detail=""):
    print(("ok   " if ok else "FAIL ") + name + ("" if ok else f" -> {detail}"), flush=True)
    if not ok:
        failures.append(name)


def wait(condition, seconds=40):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if condition():
                return True
        except (OSError, ValueError):
            pass
        time.sleep(0.3)
    return False


env = {**os.environ, "PORT": str(PORT), "DROP_AIR_NO_DISCOVERY": "1",
       "DROP_AIR_RELEASES_URL": f"http://127.0.0.1:{FAKE_PORT}/releases"}
env.pop("DROP_AIR_DATA_DIR", None)
server = subprocess.Popen([str(program), "--headless"], env=env)
try:
    check("starts", wait(lambda: call("GET", "/api/state")[0] == 200))
    status, info = call("GET", "/api/admin/update?force=1")
    check("portable copy is recognised", info.get("install_type") == "windows-portable", info)
    call("POST", "/api/admin/update")
    check("finished", wait(lambda: not call("GET", "/api/admin/update/status")[1]["running"]))
    status = call("GET", "/api/admin/update/status")[1]
    check("installed, waiting for restart", status["phase"] == "ready", status)
    check("program replaced", program.read_bytes() == newer)
    call("POST", "/api/admin/update/restart")
    check("old program quit", wait(lambda: server.poll() is not None))
    check("new program answers", wait(lambda: call("GET", "/api/admin/update/status")[1]["phase"] == ""))
    check("portable data folder kept", (work / "data").is_dir())
    check("old program removed", wait(lambda: not (work / "DropAir.exe.old").exists(), 10))
    call("POST", "/api/admin/quit")
finally:
    time.sleep(2)
    server.kill()
    fake.shutdown()

print("\nwindows update: " + ("ALL PASSED" if not failures else f"{len(failures)} FAILED"))
sys.exit(1 if failures else 0)
