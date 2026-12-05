"""Fetch only the shared ONNX feature models; use Jen's existing trained head."""
from pathlib import Path
import shutil
import urllib.request

root = Path(__file__).resolve().parent / "models/wake"
root.mkdir(parents=True, exist_ok=True)
for name in ("melspectrogram.onnx", "embedding_model.onnx"):
    target = root / name
    if target.is_file() and target.stat().st_size > 1000:
        continue
    print(f"Downloading {name}…", flush=True)
    temporary = target.with_suffix(".partial")
    with urllib.request.urlopen("https://github.com/dscripka/openWakeWord/releases/download/v0.5.1/" + name, timeout=60) as response:
        with temporary.open("wb") as output:
            shutil.copyfileobj(response, output)
    temporary.replace(target)
print("Hey Jen feature models ready; trained model: src-tauri/hey_jen.onnx")
