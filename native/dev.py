"""Native development loop: incremental Rust builds and automatic app restarts."""
from pathlib import Path
import argparse
import os
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent


def snapshot():
    paths = [ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
    for folder, suffix in [(ROOT / "src", ".rs"), (ROOT / "backend", ".py")]:
        paths.extend(folder.rglob("*" + suffix))
    return {p: p.stat().st_mtime_ns for p in paths if p.is_file()}


def stop(process, control):
    if process is None or process.poll() is not None:
        return
    control.write_text("stop", encoding="utf-8")
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.terminate()
        process.wait(timeout=5)


def launch_command(control, dashboard):
    command = [str(ROOT / "target/debug/jen-native.exe"), "--dev-control", str(control)]
    if dashboard:
        command.append("--dashboard")
    return command


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="Build the development binary and exit")
    parser.add_argument("--dashboard", action="store_true", help="Force the chat window open on launch")
    args = parser.parse_args()
    environment = dict(os.environ)
    environment.setdefault("JEN_PYTHON", str(ROOT / ".venv/Scripts/python.exe")
        if (ROOT / ".venv/Scripts/python.exe").is_file() else sys.executable)
    process = None
    control = ROOT / "target" / f"dev-control-{os.getpid()}.txt"
    control.parent.mkdir(parents=True, exist_ok=True)
    build = ["cargo", "build", "--manifest-path", str(ROOT / "Cargo.toml"), "--features", "tooling", "--locked"]
    print("Jen native dev · Rust edits rebuild; Python edits restart. Ctrl+C stops Jen.", flush=True)
    previous = snapshot()
    rebuild = True
    try:
        while True:
            if rebuild:
                before_build = snapshot()
                result = subprocess.run(build, cwd=ROOT.parent, env=environment)
                if args.check:
                    return result.returncode
                after_build = snapshot()
                if any((p.suffix == ".rs" or p.name in {"Cargo.toml", "Cargo.lock"})
                       and before_build.get(p) != after_build.get(p)
                       for p in before_build.keys() | after_build.keys()):
                    print("Source changed during compilation; rebuilding the latest save…", flush=True)
                    continue
                if result.returncode == 0:
                    control.write_text("run", encoding="utf-8")
                    process = subprocess.Popen(launch_command(control, args.dashboard), cwd=ROOT.parent, env=environment,
                        creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)
                    print(f"Jen running · PID {process.pid}" + ("" if args.dashboard else " (tray)"), flush=True)
                else:
                    print("Build failed. Save a Rust file to retry.", flush=True)
                previous = snapshot()
                rebuild = False
            time.sleep(.25)
            current = snapshot()
            if current == previous:
                continue
            # Coalesce editor saves before touching the running app.
            time.sleep(.35)
            current = snapshot()
            changed = {p for p in previous.keys() | current.keys() if previous.get(p) != current.get(p)}
            stop(process, control)
            process = None
            if any(p.suffix == ".rs" or p.name in {"Cargo.toml", "Cargo.lock"} for p in changed):
                print("Rust changed · rebuilding Jen…", flush=True)
                rebuild = True
            else:
                print("Python changed · restarting Jen…", flush=True)
                control.write_text("run", encoding="utf-8")
                process = subprocess.Popen(launch_command(control, args.dashboard), cwd=ROOT.parent, env=environment,
                    creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)
                print(f"Jen running · PID {process.pid}" + ("" if args.dashboard else " (tray)"), flush=True)
            previous = current
    except KeyboardInterrupt:
        return 0
    finally:
        stop(process, control)
        control.unlink(missing_ok=True)


if __name__ == "__main__":
    raise SystemExit(main())
