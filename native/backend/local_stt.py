"""One-utterance local Vosk worker; releases model and microphone on exit."""
from pathlib import Path
import argparse
import json
import queue
import time
import wave


def transcript(result):
    value = json.loads(result)
    words = value.get("result", [])
    if words and sum(w.get("conf", 0) for w in words) / len(words) < .45:
        return ""
    return value.get("text", "").strip()


def recognize(model_path: Path, wav_path: Path | None = None):
    from vosk import KaldiRecognizer, Model, SetLogLevel
    SetLogLevel(-1)
    model = Model(str(model_path))
    if wav_path:
        with wave.open(str(wav_path), "rb") as audio:
            if audio.getnchannels() != 1 or audio.getsampwidth() != 2:
                raise ValueError("Use mono, 16-bit PCM test audio")
            rec = KaldiRecognizer(model, audio.getframerate())
            rec.SetWords(True)
            parts = []
            while data := audio.readframes(4000):
                if rec.AcceptWaveform(data):
                    parts.append(transcript(rec.Result()))
            parts.append(transcript(rec.FinalResult()))
            return " ".join(p for p in parts if p)
    import sounddevice as sd
    blocks = queue.Queue(maxsize=24)
    failed = []
    def audio_callback(data, frames, timing, status):
        if status:
            failed.append(str(status))
        try:
            blocks.put_nowait(bytes(data))
        except queue.Full:
            failed.append("Audio processing fell behind")
    rate = int(sd.query_devices(kind="input")["default_samplerate"])
    rec = KaldiRecognizer(model, rate)
    rec.SetWords(True)
    with sd.RawInputStream(samplerate=rate, blocksize=4000, dtype="int16", channels=1, callback=audio_callback):
        print(json.dumps({"ready": True}), flush=True)
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if failed:
                raise RuntimeError("Microphone audio was interrupted. Please try again.")
            try:
                data = blocks.get(timeout=.5)
            except queue.Empty:
                continue
            if rec.AcceptWaveform(data):
                text = transcript(rec.Result())
                if text:
                    return text
        return transcript(rec.FinalResult())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--wav", type=Path)
    args = parser.parse_args()
    print(json.dumps({"text": recognize(args.model, args.wav)}, ensure_ascii=True), flush=True)
