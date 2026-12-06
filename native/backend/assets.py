"""First-run asset installation for the native build.

The installer ships the app and backend only. This module downloads the large
local model, speech models, wake features and llama.cpp runtimes on first use.
Downloads are resumable, SHA-256 verified, and reused from an existing native
or Tauri installation when possible.
"""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
import os
from pathlib import Path
import shutil
import sys
import zipfile

QWEN_URL = "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf"
WHISPER_URL = "https://huggingface.co/Systran/faster-whisper-small.en/resolve/main"
KOKORO_URL = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1"
WAKE_URL = "https://github.com/dscripka/openWakeWord/releases/download/v0.5.1"
LLAMA_URL = "https://github.com/ggml-org/llama.cpp/releases/download/b11060"


@dataclass(frozen=True)
class Asset:
    key: str
    label: str
    url: str
    relative: str
    sha256: str
    size: int
    archive: bool = False
    marker: str = ""


ASSETS: tuple[Asset, ...] = (
    Asset(
        "qwen",
        "Qwen 3.5 4B",
        QWEN_URL,
        "models/Qwen3.5-4B-Q4_K_M.gguf",
        "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        2_740_937_888,
    ),
    Asset(
        "whisper-model",
        "Whisper small.en",
        f"{WHISPER_URL}/model.bin",
        "models/whisper-small.en/model.bin",
        "62b2a45b05ee59acb4a5341b33ee35e041395d378d418a18acfe4c9e768ee37a",
        483_545_366,
    ),
    Asset(
        "whisper-config",
        "Whisper config",
        f"{WHISPER_URL}/config.json",
        "models/whisper-small.en/config.json",
        "666a9605530ac1f61fa8177f3702b4dacec9966749e42610839fcc32661d5fae",
        2_657,
    ),
    Asset(
        "whisper-tokenizer",
        "Whisper tokenizer",
        f"{WHISPER_URL}/tokenizer.json",
        "models/whisper-small.en/tokenizer.json",
        "929c5252409436dce1b38a75d1abbcb5e132d170d8e324e4e04ed915fa2d22df",
        2_128_466,
    ),
    Asset(
        "whisper-vocabulary",
        "Whisper vocabulary",
        f"{WHISPER_URL}/vocabulary.txt",
        "models/whisper-small.en/vocabulary.txt",
        "ff77588746d3a2595d32ab5b69ffd7b95ce2441ac57533cb66fc3eb575a115cf",
        422_309,
    ),
    Asset(
        "kokoro-model",
        "Kokoro voice",
        f"{KOKORO_URL}/kokoro-v1.0.int8.onnx",
        "models/kokoro/kokoro-v1.0.int8.onnx",
        "ae315a79b623f244700e4afb9246c46a26066782e049ba174bf3ba433970ee9c",
        114_119_327,
    ),
    Asset(
        "kokoro-voices",
        "Kokoro voices",
        f"{KOKORO_URL}/voices-v1.0.bin",
        "models/kokoro/voices-v1.0.bin",
        "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d",
        28_214_398,
    ),
    Asset(
        "wake-mel",
        "Hey Jen features",
        f"{WAKE_URL}/melspectrogram.onnx",
        "models/wake/melspectrogram.onnx",
        "ba2b0e0f8b7b875369a2c89cb13360ff53bac436f2895cced9f479fa65eb176f",
        1_087_958,
    ),
    Asset(
        "wake-embedding",
        "Hey Jen embedding",
        f"{WAKE_URL}/embedding_model.onnx",
        "models/wake/embedding_model.onnx",
        "70d164290c1d095d1d4ee149bc5e00543250a7316b59f31d056cff7bd3075c1f",
        1_326_578,
    ),
    Asset(
        "llama-vulkan",
        "Vulkan runtime",
        f"{LLAMA_URL}/llama-b11060-bin-win-vulkan-x64.zip",
        "llama-vulkan",
        "a5e9dee3b0c6c688080b5489efcf9c4162c354b1e8a76288f5391e99c91d6d40",
        31_848_012,
        archive=True,
        marker="llama-server.exe",
    ),
    Asset(
        "llama-cpu",
        "CPU runtime",
        f"{LLAMA_URL}/llama-b11060-bin-win-cpu-x64.zip",
        "llama-cpu",
        "d0393b195149c4042349f8103cd6c7519546c71de4288a8a149de4c55366354b",
        18_463_147,
        archive=True,
        marker="llama-server.exe",
    ),
)

TOTAL_BYTES = sum(asset.size for asset in ASSETS)


def asset_root() -> Path:
    """Where downloaded assets live.

    A source checkout keeps using ``native/models`` so the setup scripts and
    development app agree. A packaged build uses ``%LOCALAPPDATA%\\Jen\\native``.
    """
    explicit = os.environ.get("JEN_ASSET_DIR")
    if explicit:
        return Path(explicit)
    local = Path(os.environ.get("LOCALAPPDATA", str(Path.home()))) / "Jen" / "native"
    source = Path(__file__).resolve().parents[1]
    if (source / "Cargo.toml").is_file() and (source / "backend").is_dir():
        return source
    return local


def legacy_root() -> Path | None:
    """The Tauri beta's app-data folder, reused when it already has the model."""
    appdata = os.environ.get("APPDATA")
    if not appdata:
        return None
    return Path(appdata) / "com.sehaj.jen"


def wake_model() -> Path | None:
    """The trained Hey Jen head: bundled in release, or in the source tree."""
    explicit = os.environ.get("JEN_WAKE_MODEL")
    if explicit and Path(explicit).is_file():
        return Path(explicit)
    bundled = getattr(sys, "_MEIPASS", None)
    candidates = []
    if bundled:
        candidates.append(Path(bundled) / "assets" / "hey_jen.onnx")
    candidates.extend(
        [
            Path(sys.executable).resolve().parent / "hey_jen.onnx",
            asset_root().parent / "src-tauri" / "hey_jen.onnx",
            Path(__file__).resolve().parents[2] / "src-tauri" / "hey_jen.onnx",
        ]
    )
    return next((path for path in candidates if path.is_file()), None)


def existing(asset: Asset, root: Path | None = None) -> Path | None:
    root = root or asset_root()
    # The Tauri beta used the Roaming app-data folder for the LLM and Vulkan
    # runtime. Reuse those instead of downloading them again.
    legacy = legacy_root()
    if legacy and asset.key == "qwen":
        inherited = legacy / asset.relative
        if inherited.is_file() and inherited.stat().st_size == asset.size:
            return inherited
    if legacy and asset.key == "llama-vulkan":
        inherited = legacy / asset.relative
        if (inherited / asset.marker).is_file():
            return inherited

    target = root / asset.relative
    if asset.archive:
        return target if (target / asset.marker).is_file() else None
    if not target.is_file():
        return None
    if asset.size and target.stat().st_size != asset.size:
        return None
    return target


def missing(asset: Asset, root: Path | None = None) -> bool:
    return existing(asset, root) is None


def _download(asset: Asset, target: Path, progress) -> None:
    import httpx

    target.parent.mkdir(parents=True, exist_ok=True)
    partial = target.with_name(target.name + ".partial")
    have = partial.stat().st_size if partial.is_file() else 0
    if have >= asset.size:
        have = 0
        partial.unlink(missing_ok=True)
    headers = {"Range": f"bytes={have}-"} if have else {}
    mode = "ab" if have else "wb"
    downloaded = have
    with httpx.stream(
        "GET",
        asset.url,
        headers=headers,
        follow_redirects=True,
        timeout=httpx.Timeout(30.0, read=120.0),
    ) as response:
        response.raise_for_status()
        if have and response.status_code != 206:
            # The server ignored Range: restart from zero instead of appending.
            have = 0
            downloaded = 0
            mode = "wb"
            partial.unlink(missing_ok=True)
        with partial.open(mode) as output:
            for chunk in response.iter_bytes(1024 * 256):
                output.write(chunk)
                downloaded += len(chunk)
                progress(downloaded)
    if downloaded != asset.size:
        partial.unlink(missing_ok=True)
        raise RuntimeError(
            f"{asset.label} download was incomplete ({downloaded} of {asset.size} bytes)."
        )
    digest = hashlib.sha256()
    with partial.open("rb") as downloaded_file:
        for chunk in iter(lambda: downloaded_file.read(1024 * 1024), b""):
            digest.update(chunk)
    if digest.hexdigest() != asset.sha256:
        partial.unlink(missing_ok=True)
        raise RuntimeError(f"{asset.label} failed its SHA-256 check.")
    partial.replace(target)


def _extract(asset: Asset, archive: Path, target: Path) -> None:
    staging = target.with_name(target.name + ".extract")
    if staging.exists():
        shutil.rmtree(staging)
    staging.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(archive) as bundle:
        for entry in bundle.infolist():
            destination = (staging / entry.filename).resolve()
            if not destination.is_relative_to(staging.resolve()):
                raise RuntimeError(f"{asset.label} archive contains an unsafe path.")
        bundle.extractall(staging)
    if not (staging / asset.marker).is_file():
        shutil.rmtree(staging, ignore_errors=True)
        raise RuntimeError(f"{asset.label} did not contain {asset.marker}.")
    target.mkdir(parents=True, exist_ok=True)
    for child in staging.iterdir():
        destination = target / child.name
        if destination.is_dir():
            shutil.rmtree(destination, ignore_errors=True)
        elif destination.exists():
            destination.unlink()
        child.replace(destination)
    shutil.rmtree(staging, ignore_errors=True)


def ensure_assets(progress=None, root: Path | None = None) -> bool:
    """Install missing assets. Returns True when everything is present.

    ``progress`` receives ``{phase, text, percent}`` dictionaries. The download
    is intentionally synchronous: callers run it on their worker thread.
    """
    root = root or asset_root()
    root.mkdir(parents=True, exist_ok=True)
    remaining = sum(asset.size for asset in ASSETS if existing(asset, root) is None)
    if remaining:
        free = shutil.disk_usage(root).free
        required = remaining + 256 * 1024 * 1024
        if free < required:
            required_gb = max(1, (required + 1024**3 - 1) // (1024**3))
            raise RuntimeError(
                f"Jen needs {required_gb} GB free for the local components; "
                f"this drive has {free // (1024**3)} GB."
            )
    total_done = 0

    def report(text: str, percent: float) -> None:
        if progress:
            progress({"phase": "download", "text": text, "percent": percent})

    for asset in ASSETS:
        found = existing(asset, root)
        if found is not None:
            total_done += asset.size
            continue
        report(
            f"Downloading {asset.label}…",
            min(99.9, total_done / TOTAL_BYTES * 100.0),
        )
        def on_bytes(done: int, start: int = total_done, label: str = asset.label) -> None:
            report(
                f"Downloading {label}…",
                min(99.9, (start + done) / TOTAL_BYTES * 100.0),
            )

        if asset.archive:
            archive = root / ".downloads" / f"{asset.key}.zip"
            _download(asset, archive, on_bytes)
            _extract(asset, archive, root / asset.relative)
            archive.unlink(missing_ok=True)
        else:
            _download(asset, root / asset.relative, on_bytes)
        total_done += asset.size
        report(
            f"{asset.label} ready",
            min(99.9, total_done / TOTAL_BYTES * 100.0),
        )
    if progress:
        progress(
            {
                "phase": "ready",
                "text": "Local components are ready",
                "percent": 100.0,
            }
        )
    return True


def check() -> list[Asset]:
    return [asset for asset in ASSETS if missing(asset)]


if __name__ == "__main__":
    pending = check()
    print(f"Asset root: {asset_root()}")
    if not pending:
        print("All assets are installed.")
    else:
        for asset in pending:
            print(f"Missing: {asset.label} ({asset.size} bytes)")
