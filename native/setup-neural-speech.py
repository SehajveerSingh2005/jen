"""Download local neural speech assets. Inference never downloads models."""
from pathlib import Path
import hashlib
import shutil
import urllib.request
import os

root = Path(__file__).resolve().parent / "models"
os.environ.setdefault("HF_HOME", str(root.parent / "target/hf-cache"))
os.environ.setdefault("HF_HUB_DISABLE_TELEMETRY", "1")
from huggingface_hub import snapshot_download
print("Preparing Whisper small.en for local recognition…", flush=True)
snapshot_download("Systran/faster-whisper-small.en", local_dir=root / "whisper-small.en",
    allow_patterns=["config.json", "model.bin", "tokenizer.json", "vocabulary.*", "preprocessor_config.json"])
assets = {
    "kokoro-v1.0.int8.onnx": "ae315a79b623f244700e4afb9246c46a26066782e049ba174bf3ba433970ee9c",
    "voices-v1.0.bin": "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d",
}
for name, checksum in assets.items():
    target = root / "kokoro" / name
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.is_file() and hashlib.file_digest(target.open("rb"), "sha256").hexdigest() == checksum:
        continue
    print(f"Downloading {name}…", flush=True)
    temporary = target.with_suffix(target.suffix + ".partial")
    with urllib.request.urlopen("https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/" + name, timeout=90) as response:
        with temporary.open("wb") as output:
            shutil.copyfileobj(response, output)
    with temporary.open("rb") as downloaded:
        if hashlib.file_digest(downloaded, "sha256").hexdigest() != checksum:
            raise RuntimeError(f"Checksum mismatch for {name}")
    temporary.replace(target)
print("Local Whisper and Kokoro models ready.", flush=True)
