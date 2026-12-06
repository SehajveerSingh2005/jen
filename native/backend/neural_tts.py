"""Neural voice worker. Local Kokoro by default; Edge Jenny is opt-in."""
from pathlib import Path
import argparse
import asyncio
import io
import json
import os
import sys
import re
try:
    from .assets import asset_root
except ImportError:
    from assets import asset_root

_voice = None


def synthesize(text):
    voice = local_voice()
    return voice.create(text, voice="af_heart", speed=1.0, lang="en-us")


def local_voice():
    global _voice
    if _voice is not None:
        return _voice
    from kokoro_onnx import Kokoro
    root = Path(
        os.environ.get(
            "JEN_KOKORO_DIR",
            str(asset_root() / "models/kokoro"),
        )
    )
    _voice = Kokoro(str(root / "kokoro-v1.0.int8.onnx"), str(root / "voices-v1.0.bin"))
    return _voice


def play(samples, rate, first=True):
    import numpy as np
    import sounddevice as sd
    channels = 1 if samples.ndim == 1 else samples.shape[1]
    with sd.OutputStream(samplerate=rate, channels=channels, dtype="float32") as output:
        if first:
            print(json.dumps({"phase":"playing"}),flush=True)
        step = max(1, int(rate*.08))
        for start in range(0,len(samples),step):
            block = np.asarray(samples[start:start+step],dtype=np.float32)
            print(json.dumps({"level":round(min(1.0,float(np.sqrt(np.mean(block*block)))*8),3)}),flush=True)
            output.write(block)
    print(json.dumps({"level":0}),flush=True)


def speak_request(text, provider):
    if provider == "online":
        samples,rate=asyncio.run(online_audio(text))
        play(samples,rate)
    else:
        # Begin playback after the first sentence instead of waiting for the
        # entire answer. The loaded model is reused across nearby requests.
        sentences=[part for part in re.split(r"(?<=[.!?])\s+",text.strip()) if part]
        for i,sentence in enumerate(sentences):
            samples,rate=synthesize(sentence)
            play(samples,rate,first=i==0)


async def online_audio(text):
    import edge_tts
    content = bytearray()
    async for chunk in edge_tts.Communicate(text, "en-US-JennyNeural").stream():
        if chunk["type"] == "audio":
            content.extend(chunk["data"])
    import soundfile as sf
    return sf.read(io.BytesIO(content), dtype="float32")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--provider", choices=["local", "online"], default="local")
    parser.add_argument("--wav", type=Path, help="Write a local voice sample instead of playing it")
    parser.add_argument("--serve",action="store_true")
    args = parser.parse_args()
    if args.serve:
        local_voice()
        print(json.dumps({"ready":True}),flush=True)
        for line in sys.stdin:
            try:
                request=json.loads(line)
                speak_request(request["text"],"local")
                print(json.dumps({"done":True}),flush=True)
            except Exception as error:
                print(json.dumps({"error":str(error)[:400]}),flush=True)
        return
    request = json.loads(sys.stdin.read())
    text = request["text"]
    samples, rate = synthesize(text) if args.provider == "local" else asyncio.run(online_audio(text))
    if args.wav:
        import soundfile as sf
        sf.write(str(args.wav), samples, rate)
    else:
        play(samples,rate)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(json.dumps({"error": str(error)[:400]}), flush=True)
        raise SystemExit(1)
