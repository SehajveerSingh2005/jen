"""Stage a native Windows release and optionally build the Inno Setup installer.

The installer contains the Rust shell and the packaged Python backend. Large
models/runtimes are downloaded by the app on first launch instead of being
embedded in the installer.
"""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parent
STAGE = ROOT / "release" / "Jen"
DIST = ROOT / "dist"
VERSION_RE = re.compile(r'^version\s*=\s*"([^"]+)"', re.MULTILINE)


def version() -> str:
    configured = os.environ.get("JEN_VERSION")
    if configured:
        return configured.lstrip("v")
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = VERSION_RE.search(cargo)
    return match.group(1) if match else "0.0.0"


def run(command: list[str], cwd: Path = REPO) -> None:
    print("+", " ".join(command))
    subprocess.run(command, cwd=cwd, check=True)


def build_backend() -> None:
    python = ROOT / ".venv" / "Scripts" / "python.exe"
    if not python.is_file():
        python = Path(sys.executable)
    run([str(python), str(ROOT / "build_backend.py"), "--clean"])


def build_shell() -> None:
    run(
        [
            "cargo",
            "build",
            "--release",
            "--locked",
            "--manifest-path",
            str(ROOT / "Cargo.toml"),
        ],
        cwd=REPO,
    )


def stage() -> None:
    shutil.rmtree(STAGE, ignore_errors=True)
    STAGE.mkdir(parents=True)
    shutil.copy2(ROOT / "target" / "release" / "jen-native.exe", STAGE / "jen-native.exe")
    shutil.copytree(
        ROOT / "dist" / "jen-backend",
        STAGE / "backend",
        ignore=shutil.ignore_patterns("*.pdb"),
    )
    for name in ("LICENSE", "README.md"):
        source = REPO / name
        if source.is_file():
            shutil.copy2(source, STAGE / name)
    native_readme = ROOT / "README.md"
    if native_readme.is_file():
        shutil.copy2(native_readme, STAGE / "README-native.md")
    print(f"Staged release in {STAGE}")


def installer(version_text: str) -> Path | None:
    candidates = [
        Path(os.environ.get("INNO_SETUP", "")),
        Path(r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe"),
        Path(r"C:\Program Files\Inno Setup 6\ISCC.exe"),
    ]
    iscc = next((path for path in candidates if path.is_file()), None)
    if iscc is None:
        print("Inno Setup not found; skipping installer (set INNO_SETUP to ISCC.exe).")
        return None
    template = (ROOT / "installer" / "jen.iss").read_text(encoding="utf-8")
    script = ROOT / "target" / "jen.iss"
    script.write_text(
        template.replace("{{VERSION}}", version_text),
        encoding="utf-8",
    )
    run([str(iscc), str(script)], cwd=ROOT)
    result = DIST / f"Jen-Setup-{version_text}.exe"
    if not result.is_file():
        raise SystemExit(f"Installer not produced: {result}")
    digest = hashlib.sha256(result.read_bytes()).hexdigest()
    (result.with_suffix(".exe.sha256")).write_text(
        f"{digest}  {result.name}\n", encoding="ascii"
    )
    print(f"Installer ready: {result}")
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--skip-cargo", action="store_true")
    parser.add_argument("--skip-backend", action="store_true")
    parser.add_argument("--no-installer", action="store_true")
    args = parser.parse_args()
    if not args.skip_backend:
        build_backend()
    if not args.skip_cargo:
        build_shell()
    stage()
    if not args.no_installer:
        installer(version())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
