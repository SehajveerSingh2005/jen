"""Build the native Python backend as a one-folder executable.

The onedir layout starts faster than onefile and keeps model/speech DLLs
visible to Windows. Run with the native virtual environment:

    native/.venv/Scripts/python.exe native/build_backend.py
"""
from __future__ import annotations

import argparse
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parent
NAME = "jen-backend"
ENTRY = ROOT / "backend" / "main.py"
HEY_JEN = REPO / "src-tauri" / "hey_jen.onnx"
DIST = ROOT / "dist"
BUILD = ROOT / "target" / "pyinstaller"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--clean", action="store_true", help="Remove previous output first")
    args = parser.parse_args()
    if args.clean:
        shutil.rmtree(DIST / NAME, ignore_errors=True)
        shutil.rmtree(BUILD, ignore_errors=True)
    if not ENTRY.is_file():
        raise SystemExit(f"Backend entry point missing: {ENTRY}")
    if not HEY_JEN.is_file():
        raise SystemExit(f"Wake model missing: {HEY_JEN}")

    command = [
        sys.executable,
        "-m",
        "PyInstaller",
        "--noconfirm",
        "--clean",
        "--onedir",
        "--console",
        "--name",
        NAME,
        "--distpath",
        str(DIST),
        "--workpath",
        str(BUILD),
        "--specpath",
        str(BUILD),
        "--paths",
        str(ROOT / "backend"),
        "--paths",
        str(REPO / "src-tauri" / "sidecar"),
        "--add-data",
        f"{HEY_JEN};assets",
        # These packages carry native DLLs, data files or import-time globals
        # that PyInstaller's static analysis does not reliably follow.
        "--collect-all=faster_whisper",
        "--collect-all=ctranslate2",
        "--collect-all=av",
        "--collect-all=tokenizers",
        "--collect-all=huggingface_hub",
        "--collect-all=kokoro_onnx",
        "--collect-all=openwakeword",
        "--collect-all=onnxruntime",
        "--collect-all=sounddevice",
        "--collect-all=soundfile",
        "--collect-all=speech_recognition",
        "--collect-all=vosk",
        "--collect-all=pyautogui",
        "--collect-all=pygetwindow",
        "--collect-all=screen_brightness_control",
        "--collect-all=edge_tts",
        str(ENTRY),
    ]
    print("Building", ENTRY)
    subprocess.run(command, check=True, cwd=REPO)
    executable = DIST / NAME / f"{NAME}.exe"
    if not executable.is_file():
        raise SystemExit(f"PyInstaller did not produce {executable}")
    print(f"Backend ready: {executable}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
