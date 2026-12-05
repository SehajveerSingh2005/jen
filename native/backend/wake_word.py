"""Persistent local Hey Jen detector with pause/resume and in-memory pre-roll.

The worker stays loaded between turns. Rust pauses it while Jen is thinking or
speaking, then resumes it immediately after the turn instead of killing and
reloading openWakeWord/Whisper.
"""
from collections import deque
from pathlib import Path
import argparse
import json
import os
import re
import sys
import threading
import time

PRESETS = {
    "balanced": (0.50, 0.30, 2),
    "sensitive": (0.35, 0.20, 2),
    "strict": (0.65, 0.45, 2),
}


def emit(kind, text="", **data):
    print(json.dumps({"version": 1, "id": 0, "type": kind, "text": text, **data}, ensure_ascii=True), flush=True)


def triggered(scores, sensitivity="balanced", peak=None, frame=None, frames=None):
    default_peak, default_frame, default_frames = PRESETS[sensitivity]
    peak = default_peak if peak is None else peak
    frame = default_frame if frame is None else frame
    frames = default_frames if frames is None else frames
    return max(scores, default=0) >= peak and sum(score >= frame for score in scores) >= frames


_WAKE_PREFIX = re.compile(
    r"^\s*(?:(?:okay|ok|so|um|uh)[,.\s]+)?"
    r"(?:hey[\s,]+)?"
    r"(?:jen|jenn|jenna|jane|jan|gen|gem|jam|john|june|gina|agent|pigeon)\b"
    r"[\s,.!:-]*",
    re.I,
)


def strip_wake(text):
    """Remove the wake phrase and its common near-miss transcriptions."""
    previous = None
    while previous != text:
        previous = text
        text = _WAKE_PREFIX.sub("", text, count=1)
    return text.strip()


def detector():
    from openwakeword.model import Model
    root = Path(__file__).resolve().parents[1]
    head = Path(os.environ.get("JEN_WAKE_MODEL", str(root.parent / "src-tauri/hey_jen.onnx")))
    features = root / "models/wake"
    if not head.is_file() or not all((features / f).is_file() for f in ("melspectrogram.onnx", "embedding_model.onnx")):
        raise RuntimeError("Hey Jen model missing. Run native/setup-wake.py; JEN_WAKE_MODEL can select your trained ONNX file.")
    return Model(wakeword_models=[str(head)], inference_framework="onnx",
        melspec_model_path=str(features / "melspectrogram.onnx"),
        embedding_model_path=str(features / "embedding_model.onnx"))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--provider", choices=["local", "online"], default="local")
    parser.add_argument("--check", action="store_true", help="Load the real model and evaluate silence, without opening a microphone")
    parser.add_argument("--sensitivity", choices=["balanced", "sensitive", "strict"], default="balanced")
    parser.add_argument("--peak", type=float)
    parser.add_argument("--frame", type=float)
    parser.add_argument("--frames", type=int)
    parser.add_argument("--pause", type=float)
    args = parser.parse_args()
    import numpy as np
    model = detector()
    if args.check:
        for _ in range(30):
            model.predict(np.zeros(1280, dtype=np.int16))
        emit("wake_checked", "Custom Hey Jen ONNX loaded and silence evaluated")
        return

    import speech_recognition as sr
    from neural_stt import PAUSE_SECONDS, local_model, make_recognizer, microphone, recognize_audio
    peak = args.peak if args.peak is not None else PRESETS[args.sensitivity][0]
    frame = args.frame if args.frame is not None else PRESETS[args.sensitivity][1]
    frames = args.frames if args.frames is not None else PRESETS[args.sensitivity][2]
    pause = PAUSE_SECONDS if args.pause is None else args.pause
    stt_model = local_model() if args.provider == "local" else None
    # Fill the feature history before announcing readiness, so the first
    # real wake phrase is not consumed as extractor warm-up.
    for _ in range(20):
        model.predict(np.zeros(1280, dtype=np.int16))

    state = {
        "paused": False,
        "stop": False,
        "peak": max(0.2, min(0.95, float(peak))),
        "frame": max(0.1, min(0.8, float(frame))),
        "frames": max(1, min(5, int(frames))),
        "pause": max(1.0, min(5.0, float(pause))),
        "provider": args.provider,
        "quiet_until": 0.0,
    }
    lock = threading.Lock()

    def controls():
        for line in sys.stdin:
            try:
                request = json.loads(line)
            except Exception:
                continue
            with lock:
                kind = request.get("type")
                if kind == "pause":
                    state["paused"] = True
                elif kind == "resume":
                    state["paused"] = False
                    state["quiet_until"] = time.monotonic() + .35
                    state["peak"] = max(0.2, min(0.95, float(request.get("peak", state["peak"]))))
                    state["frame"] = max(0.1, min(0.8, float(request.get("frame", state["frame"]))))
                    state["frames"] = max(1, min(5, int(request.get("frames", state["frames"]))))
                    state["pause"] = max(1.0, min(5.0, float(request.get("pause", state["pause"]))))
                    if "online" in request:
                        state["provider"] = "online" if request.get("online") else "local"
                elif kind == "config":
                    state["peak"] = max(0.2, min(0.95, float(request.get("peak", state["peak"]))))
                    state["frame"] = max(0.1, min(0.8, float(request.get("frame", state["frame"]))))
                    state["frames"] = max(1, min(5, int(request.get("frames", state["frames"]))))
                    state["pause"] = max(1.0, min(5.0, float(request.get("pause", state["pause"]))))
                    if "online" in request:
                        state["provider"] = "online" if request.get("online") else "local"
                elif kind == "stop":
                    state["stop"] = True

    threading.Thread(target=controls, daemon=True).start()
    # A fresh detector begins after playback buffers have drained.
    time.sleep(.4)
    recent = deque(maxlen=12)
    pre_roll = deque(maxlen=20)
    with microphone() as source:
        emit("wake_ready", "Hey Jen is listening locally")
        last_score = time.monotonic()
        peak_seen = 0.0
        while True:
            with lock:
                if state["stop"]:
                    break
                paused = state["paused"]
                quiet_until = state["quiet_until"]
                peak = state["peak"]
                frame = state["frame"]
                frames = state["frames"]
                pause = state["pause"]
                provider = state["provider"]
            raw = source.stream.read(1280)
            if paused or time.monotonic() < quiet_until:
                pre_roll.clear()
                recent.clear()
                peak_seen = 0.0
                last_score = time.monotonic()
                continue
            pre_roll.append(raw)
            predictions = model.predict(np.frombuffer(raw, dtype=np.int16))
            score = float(max(predictions.values(), default=0))
            peak_seen = max(peak_seen, score)
            recent.append(score)
            if time.monotonic() - last_score > .5:
                import audioop
                emit("wake_score", score=peak_seen, rms=float(audioop.rms(raw, 2)))
                last_score = time.monotonic()
                peak_seen = 0.0
            if not triggered(recent, args.sensitivity, peak, frame, frames):
                continue
            with lock:
                state["paused"] = True
            emit("wake_detected", "Listening…")
            source.on_level = lambda level: emit("wake_level", level=round(level, 3))
            recognizer = make_recognizer(pause)
            # The wake phrase precedes the command; keep the start detector
            # conservative but let the command tail use the configured pause.
            recognizer.energy_threshold = 200
            prefix = b"".join(pre_roll)
            try:
                following = recognizer.listen(source, timeout=6, phrase_time_limit=18)
                raw = prefix + following.get_raw_data(convert_rate=16000, convert_width=2)
            except sr.WaitTimeoutError:
                raw = prefix
            except Exception as error:
                emit("wake_error", str(error)[:400] or "Hey Jen couldn't use the microphone.")
                break
            source.on_level = None
            emit("wake_transcribing", "Transcribing…")
            if provider == "local" and stt_model is None:
                stt_model = local_model()
            try:
                text = strip_wake(recognize_audio(
                    sr.AudioData(raw, 16000, 2),
                    provider,
                    stt_model if provider == "local" else None,
                ))
            except sr.UnknownValueError:
                text = ""
            except Exception:
                text = ""
            emit("wake_transcript" if text else "wake_empty",
                 text or "I didn't catch a request after Hey Jen.")
            pre_roll.clear()
            recent.clear()
            # Rust sends resume after the assistant turn and any TTS. Until
            # then the loop drains the microphone without scoring.


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        emit("wake_error", str(error)[:400] or "Hey Jen couldn't use the microphone. Please try again.")
        raise SystemExit(1)
