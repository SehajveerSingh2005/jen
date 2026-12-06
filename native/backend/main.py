"""Versioned JSON-lines bridge. Input is serialized; no microphone at startup."""
from pathlib import Path
import json
import os
import sys
import threading

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "src-tauri/sidecar"))
from memory import MemoryStore

try:  # package import in tests; flat import when this file is the script.
    from .flow import Assistant
    from .runtime import LocalModel
    from . import assets, speech
except ImportError:
    from flow import Assistant
    from runtime import LocalModel
    import assets
    import speech

VERSION = 1


def emit(payload):
    print(json.dumps({"version": VERSION, **payload}, ensure_ascii=True), flush=True)


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    if hasattr(sys.stdin, "reconfigure"):
        sys.stdin.reconfigure(encoding="utf-8")
    current = 0
    def state(phase, detail):
        emit({"id": current, "type": "state", "phase": phase, "text": detail})
    data = Path(os.environ.get("JEN_DATA_DIR", str(Path(os.environ.get("LOCALAPPDATA", str(REPO / "native/target"))) / "Jen/native")))
    data.mkdir(parents=True, exist_ok=True)
    memory = MemoryStore(str(data / "facts.sqlite"))
    model = LocalModel(REPO, state)
    assistant = Assistant(memory, model.get, state, dry_run="--dry-run" in sys.argv,
        event=lambda payload: emit({"id": 0, **payload}))
    emit({"id": 0, "type": "ready", "text": "Ready · local processing"})
    try:
        for line in sys.stdin:
            model.active()
            try:
                request = json.loads(line)
                if not isinstance(request, dict) or request.get("version") != VERSION:
                    raise ValueError("Unsupported request version.")
                if request.get("type")=="prepare":
                    speech.prepare(request.get("speech","local"));continue
                if request.get("type")=="warmup":
                    provider=request.get("speech","local")
                    speak=request.get("speak") is True
                    def setup_event(payload):
                        emit({"id":0,"type":"setup",**payload})
                    def warm_model():
                        try:
                            missing = assets.check()
                            if missing:
                                setup_event({"phase":"start","text":f"Installing {len(missing)} local components…","percent":0.0})
                                assets.ensure_assets(setup_event)
                                setup_event({"phase":"ready","text":"Starting the local model…","percent":100.0})
                            if speak:
                                speech.prepare(provider, keep_warm=True)
                            speech.prepare_listen(provider)
                            model.get()
                            # Prime the action prompt + tool schemas so the first
                            # real request does not pay prompt evaluation.
                            try:
                                assistant.warmup()
                            except Exception:
                                pass
                            emit({"id":0,"type":"warmup","text":"Ready · local processing"})
                        except Exception as error:
                            setup_event({"phase":"error","text":f"Local setup failed: {str(error)[:300]}","percent":0.0})
                            emit({"id":0,"type":"warmup","text":f"Local model unavailable: {str(error)[:300]}"})
                        # Do not start the idle-release timer: startup warmup
                        # deliberately stays resident until the first request
                        # completes.
                    threading.Thread(target=warm_model,daemon=True).start()
                    continue
                kind = request.get("type")
                if kind == "shutdown":
                    break
                current = request.get("id")
                if not isinstance(current, int) or isinstance(current, bool) or current < 1:
                    raise ValueError("Invalid request ID.")
                if kind not in {"text", "listen"}:
                    raise ValueError("Unknown request type.")
                text = request.get("text", "")
                provider = request.get("speech", "local")
                if provider not in {"local", "online"}:
                    raise ValueError("Unknown speech provider.")
                if request.get("speak") is True:speech.prepare(provider)
                if kind == "listen":
                    followup = bool(request.get("followup", False))
                    state("thinking", "Preparing speech…")
                    pause = float(request.get("pause", speech.DEFAULT_PAUSE_SECONDS))
                    listen_timeout = max(2.0, min(30.0, float(request.get("listen_timeout", 6))))
                    try:
                        text = speech.listen(lambda: state("listening", "Listening…"), provider,
                            lambda: state("thinking", "Transcribing…"),
                            lambda level:emit({"id":current,"type":"level","level":level}),
                            timeout=listen_timeout, pause_seconds=pause)
                    except Exception:
                        if not followup:
                            raise
                        text = ""
                    if not text:
                        if followup:
                            state("idle", "Ready")
                            emit({"id": current, "type": "followup_empty", "text": "No follow-up."})
                            continue
                        raise ValueError("I didn't catch that. Try again or type your request.")
                    emit({"id": current, "type": "transcript", "text": text})
                if not isinstance(text, str):
                    raise ValueError("Request text must be a string.")
                state("thinking", "Working locally…")
                ok, reply, route = assistant.process(text)
                emit({"id": current, "type": "reply", "ok": ok, "text": reply, "route": route})
                if ok and request.get("speak") is True:
                    state("thinking", "Preparing voice…")
                    try:
                        speech.speak(reply, provider, lambda: state("speaking", "Speaking…"),
                            lambda level:emit({"id":current,"type":"level","level":level}))
                    except Exception:
                        emit({"id": current, "type": "notice", "text": "Text reply is ready, but speech failed. Check speech setup or choose another speech mode."})
                state("idle" if ok else "error", "Ready" if ok else reply)
                emit({"id": current, "type": "done", "ok": ok})
            except Exception as error:
                # Never write tracebacks, prompts or credentials into the protocol.
                emit({"id": current if isinstance(current, int) else 0, "type": "error", "text": str(error)[:500]})
            finally:
                model.idle()
    finally:
        model.close()
        speech.close()
        memory.close()


if __name__ == "__main__":
    if "--setup-check" in sys.argv:
        from assets import check

        print(json.dumps({"missing": [asset.key for asset in check()]}))
    elif "--wake" in sys.argv:
        sys.argv.remove("--wake")
        from wake_word import main as wake_main
        wake_main()
    else:
        main()
