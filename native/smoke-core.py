"""Development smoke test: one real local-model answer, no speech or OS actions."""
from pathlib import Path
import json
import os
import subprocess
import sys

root = Path(__file__).resolve().parent
requests = [
    {"version": 1, "id": 1, "type": "text", "text": "what time is it?", "speak": False},
    {"version": 1, "id": 2, "type": "text", "text": "What is 2 plus 2? Answer in a few words.", "speak": False},
    {"version": 1, "id": 3, "type": "text", "text": "Multiply that answer by 3.", "speak": False},
]
process = subprocess.Popen([sys.executable, str(root / "backend/main.py"), "--dry-run"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    text=True, encoding="utf-8", creationflags=subprocess.CREATE_NO_WINDOW,
    env={**os.environ, "JEN_DATA_DIR": str(root / "target/smoke-data")})
try:
    output, errors = process.communicate("".join(json.dumps(r) + "\n" for r in requests), timeout=180)
finally:
    if process.poll() is None:
        # The PID belongs to this smoke test. Stop descendants before the host.
        subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"],
            capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW, timeout=10)
        process.wait(timeout=10)
events = [json.loads(line) for line in output.splitlines()]
for event in events:
    print(json.dumps(event, ensure_ascii=True), flush=True)
assert process.returncode == 0, errors
assert not [e for e in events if e["type"] == "error"], "Core reported an error"
replies = {e["id"]: e for e in events if e["type"] == "reply"}
assert all(replies.get(i, {}).get("ok") for i in (1, 2, 3)), "Missing successful turn"
assert replies[1]["route"] == "shortcut"
assert "4" in replies[2]["text"] or "four" in replies[2]["text"].lower()
assert "12" in replies[3]["text"] or "twelve" in replies[3]["text"].lower()
print("PASS: shortcut, real local inference, and follow-up context")
