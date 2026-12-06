"""One-shot speech input: local Whisper, or Google only when explicitly selected."""
from pathlib import Path
import argparse
import json
import os
try:
    from .assets import asset_root
except ImportError:
    from assets import asset_root

# SpeechRecognition's 0.8 s default ends a phrase at the first thinking pause,
# which cuts the end off sentences such as "the meaning of a … dicot". Keep
# enough trailing pause for natural hesitation; the UI exposes this value.
PAUSE_SECONDS = 2.8
NON_SPEAKING_SECONDS = 0.9


def make_recognizer(pause_seconds=None):
    import speech_recognition as sr
    pause = max(1.0, min(5.0, float(PAUSE_SECONDS if pause_seconds is None else pause_seconds)))
    recognizer = sr.Recognizer()
    recognizer.pause_threshold = pause
    recognizer.non_speaking_duration = min(NON_SPEAKING_SECONDS, max(0.4, pause * 0.45))
    recognizer.phrase_threshold = 0.25
    return recognizer


def microphone(on_level=None):
    import speech_recognition as sr
    import sounddevice as sd
    class Source(sr.AudioSource):
        CHUNK = 1280
        SAMPLE_RATE = 16000
        SAMPLE_WIDTH = 2
        def __init__(self):
            self.stream = None
            self.device = None
            self.on_level = on_level
        def __enter__(self):
            self.device = sd.RawInputStream(samplerate=self.SAMPLE_RATE, channels=1, dtype="int16", blocksize=self.CHUNK)
            self.device.start()
            source = self
            class Stream:
                def read(self, frames):
                    data, overflow = source.device.read(frames)
                    if overflow:
                        raise RuntimeError("Microphone audio overflowed; please try again.")
                    if source.on_level is not None:
                        import audioop
                        source.on_level(min(1.0, audioop.rms(bytes(data), 2) / 2200.0))
                    return bytes(data)
            self.stream = Stream()
            return self
        def __exit__(self, *_):
            self.device.stop()
            self.device.close()
            self.stream = None
    return Source()


def capture_audio(on_ready, on_level=None, timeout=6, pause_seconds=None):
    recognizer = make_recognizer(pause_seconds)
    with microphone(on_level) as source:
        # A short calibration is enough for the quiet microphones Jen targets.
        recognizer.adjust_for_ambient_noise(source, duration=.35)
        # Keep the end-of-phrase detector below quiet speech peaks; the old
        # 700 cap could sit above every word from a low-gain microphone.
        recognizer.energy_threshold = min(320, max(80, recognizer.energy_threshold))
        on_ready()
        return recognizer.listen(source, timeout=timeout, phrase_time_limit=18)


def transcribe(audio, model):
    # The recorder already found speech. A second VAD pass and a segment-level
    # no_speech_prob cutoff were discarding short commands such as "open Chrome".
    segments, _ = model.transcribe(audio, language="en", beam_size=5,
        condition_on_previous_text=False, vad_filter=False,
        no_speech_threshold=None)
    return " ".join(segment.text.strip() for segment in segments).strip()


def normalized_pcm(audio):
    """Mono float samples at 16 kHz with bounded gain for both engines."""
    import numpy as np
    pcm = np.frombuffer(audio.get_raw_data(convert_rate=16000, convert_width=2),
        dtype="<i2").astype(np.float32) / 32768.0
    if len(pcm) == 0:
        return None
    peak = float(np.max(np.abs(pcm)))
    if peak < .002:
        return None
    # The same bounded gain local Whisper receives; Google otherwise gets the
    # unmodified, often very quiet, Realtek array signal.
    pcm *= min(3.0, .8 / max(peak, .001))
    return np.clip(pcm, -1.0, 1.0)


def local_model():
    from faster_whisper import WhisperModel
    path = Path(
        os.environ.get(
            "JEN_WHISPER_MODEL",
            str(asset_root() / "models/whisper-small.en"),
        )
    )
    if not (path / "model.bin").is_file():
        raise RuntimeError("Local Whisper is not installed yet; Jen could not fetch it.")
    return WhisperModel(str(path), device="cpu", compute_type="int8", cpu_threads=min(6, os.cpu_count() or 4), local_files_only=True)


def recognize_audio(audio, provider="local", model=None):
    import numpy as np
    pcm = normalized_pcm(audio)
    if pcm is None:
        return ""
    if provider == "online":
        import speech_recognition as sr
        pcm = (pcm * 32767).astype("<i2")
        return sr.Recognizer().recognize_google(
            sr.AudioData(pcm.tobytes(), 16000, 2), language="en-IN")
    if provider != "local":
        raise ValueError("Unknown speech provider")
    # Add context around short phrases without saving recordings.
    pcm = np.pad(pcm, (4000, 4000))
    return transcribe(pcm, model if model is not None else local_model())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--provider", choices=["local", "online"], default="local")
    parser.add_argument("--wav", type=Path)
    parser.add_argument("--serve", action="store_true")
    parser.add_argument("--timeout", type=float, default=6.0)
    parser.add_argument("--pause", type=float, default=PAUSE_SECONDS)
    args = parser.parse_args()
    if args.serve:
        # Load once, then reuse Whisper across Talk requests. The microphone
        # still opens per request, so nothing listens while Jen is idle.
        model = local_model() if args.provider == "local" else None
        print(json.dumps({"ready": True}), flush=True)
        import speech_recognition as sr
        for line in sys.stdin:
            try:
                request = json.loads(line)
                if request.get("type") == "shutdown":
                    break
                timeout = float(request.get("timeout", args.timeout))
                pause = float(request.get("pause", args.pause))
                try:
                    audio = capture_audio(
                        lambda: print(json.dumps({"ready": True}), flush=True),
                        lambda level: print(json.dumps({"level": round(level, 3)}), flush=True),
                        timeout=timeout,
                        pause_seconds=pause,
                    )
                except sr.WaitTimeoutError:
                    print(json.dumps({"text": "", "done": True}), flush=True)
                    continue
                print(json.dumps({"phase": "transcribing"}), flush=True)
                text = recognize_audio(audio, args.provider, model)
                print(json.dumps({"text": text, "done": True}), flush=True)
            except Exception as error:
                print(json.dumps({"error": str(error)[:400] or "Speech failed."}), flush=True)
        return
    model = None
    if args.provider == "local" and args.wav:
        model = local_model()
    if args.wav:
        if args.provider != "local":
            raise ValueError("File tests only support local recognition.")
        text = transcribe(str(args.wav), model)
    else:
        import speech_recognition as sr
        try:
            audio = capture_audio(
                lambda: print(json.dumps({"ready": True}), flush=True),
                lambda level: print(json.dumps({"level": round(level,3)}), flush=True),
                timeout=args.timeout,
                pause_seconds=args.pause,
            )
        except sr.WaitTimeoutError:
            print(json.dumps({"text": ""}), flush=True)
            return
        print(json.dumps({"phase": "transcribing"}), flush=True)
        text = recognize_audio(audio, args.provider, model)
    print(json.dumps({"text": text}, ensure_ascii=True), flush=True)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(json.dumps({"error": str(error)[:400] or "Speech wasn't understood. Please try again."}), flush=True)
        raise SystemExit(1)
