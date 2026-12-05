"""Local neural speech by default; Google/Jenny only when explicitly selected."""
import base64
import subprocess
import json
import os
import sys
import threading
from pathlib import Path

DEFAULT_PAUSE_SECONDS = 2.8

UTF8 = "[Console]::InputEncoding=[Text.UTF8Encoding]::new();[Console]::OutputEncoding=[Text.UTF8Encoding]::new();"
RECOGNIZE = UTF8 + r"""
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Speech
$engine=[System.Speech.Recognition.SpeechRecognitionEngine]::new()
try {
  $engine.LoadGrammar([System.Speech.Recognition.DictationGrammar]::new())
  $engine.SetInputToDefaultAudioDevice()
  $engine.InitialSilenceTimeout=[TimeSpan]::FromSeconds(6)
  $engine.EndSilenceTimeout=[TimeSpan]::FromSeconds(1)
  [Console]::WriteLine('{"ready":true}')
  $result=$engine.Recognize([TimeSpan]::FromSeconds(15))
  $text=''
  if($null -ne $result -and $result.Confidence -ge 0.45){$text=$result.Text}
  [Console]::WriteLine((@{text=$text}|ConvertTo-Json -Compress))
} finally {$engine.Dispose()}
"""
SPEAK = UTF8 + r"""
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Speech
$voice=[System.Speech.Synthesis.SpeechSynthesizer]::new()
try {$voice.Speak([Console]::In.ReadToEnd())} finally {$voice.Dispose()}
"""


def run(script: str, text: str = "", timeout: float = 25) -> str:
    # Only fixed scripts enter -EncodedCommand; user text travels through stdin.
    command = base64.b64encode(script.encode("utf-16-le")).decode("ascii")
    result = subprocess.run(
        ["powershell.exe", "-NoProfile", "-NonInteractive", "-EncodedCommand", command],
        input=text, capture_output=True, text=True, encoding="utf-8", timeout=timeout,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    if result.returncode:
        raise RuntimeError("Windows speech is unavailable. Check the default microphone and installed Windows speech language.")
    return result.stdout.strip()


def capture(command, on_ready=lambda: None, *, on_processing=lambda: None, on_playing=lambda: None, on_level=lambda _: None, input_text=None):
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        stdin=subprocess.PIPE if input_text is not None else subprocess.DEVNULL,
        text=True, encoding="utf-8", creationflags=subprocess.CREATE_NO_WINDOW)
    timer = threading.Timer(120, process.kill)
    timer.start()
    text = ""
    try:
        if input_text is not None:
            process.stdin.write(input_text)
            process.stdin.close()
        for line in process.stdout:
            event = json.loads(line)
            if event.get("error"):
                raise RuntimeError(event["error"])
            if event.get("ready") is True:
                on_ready()
            if event.get("phase") == "transcribing":
                on_processing()
            if event.get("phase") == "playing":
                on_playing()
            if "level" in event:
                on_level(event["level"])
            if "text" in event:
                text = event["text"]
        if process.wait(timeout=3):
            raise RuntimeError("Local speech input is unavailable.")
        return text
    finally:
        timer.cancel()
        if process.poll() is None:
            process.kill()
            process.wait(timeout=3)


def listen_legacy(on_ready=lambda: None) -> str:
    # Prefer the OS recognizer when installed. Many Windows installations have
    # a speaking voice but no dictation pack, so a local model is the fallback.
    try:
        encoded = base64.b64encode(RECOGNIZE.encode("utf-16-le")).decode("ascii")
        return capture(["powershell.exe", "-NoProfile", "-NonInteractive", "-EncodedCommand", encoded], on_ready)
    except RuntimeError:
        model = Path(os.environ.get("JEN_STT_MODEL", str(Path(__file__).resolve().parents[1]
            / "models/vosk-model-small-en-us-0.15")))
        if not (model / "am/final.mdl").is_file():
            raise RuntimeError("Local speech model missing. Run python native/setup-speech.py, then try Talk again.") from None
        try:
            return capture([sys.executable, str(Path(__file__).with_name("local_stt.py")), "--model", str(model)], on_ready)
        except RuntimeError:
            raise RuntimeError("Couldn't use the local microphone. Check Windows microphone access and install native/requirements.txt.")


def listen(on_ready=lambda: None, provider="local", on_processing=lambda: None, on_level=lambda _: None,
           timeout=6, pause_seconds=DEFAULT_PAUSE_SECONDS) -> str:
    if provider not in {"local", "online"}:
        raise ValueError("Unknown speech provider")
    if provider == "local":
        return _listen.listen(on_ready, on_processing, on_level, timeout=timeout,
            pause_seconds=pause_seconds)
    return capture([sys.executable, str(Path(__file__).with_name("neural_stt.py")),
        "--provider", provider, "--timeout", str(timeout), "--pause", str(pause_seconds)],
        on_ready, on_processing=on_processing, on_level=on_level)


def speak(text: str, provider="local", on_playing=lambda: None, on_level=lambda _: None) -> None:
    if provider not in {"local", "online"}:
        raise ValueError("Unknown speech provider")
    if provider == "local":
        _voice.speak(text,on_playing,on_level)
    else:
        capture([sys.executable, str(Path(__file__).with_name("neural_tts.py")), "--provider", provider],
            on_playing=on_playing, on_level=on_level, input_text=json.dumps({"text": text}))


class VoiceService:
    def __init__(self):
        self.lock=threading.RLock()
        self.process=None
        self.timer=None
    def _active(self):
        if self.timer:
            self.timer.cancel();self.timer=None
    def _start(self):
        if self.process is not None and self.process.poll() is None:
            return self.process
        self.process=subprocess.Popen([sys.executable,str(Path(__file__).with_name("neural_tts.py")),"--serve"],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,
            text=True,encoding="utf-8",creationflags=subprocess.CREATE_NO_WINDOW)
        # Bound startup so a missing audio dependency cannot hang a request.
        watchdog=threading.Timer(30,self.process.kill);watchdog.start()
        try:
            event=json.loads(self.process.stdout.readline())
            if not event.get("ready"):
                raise RuntimeError(event.get("error","Local voice failed to load"))
        finally:
            watchdog.cancel()
        return self.process
    def prepare(self, keep_warm=False):
        def warm():
            try:
                with self.lock:
                    self._active();self._start()
                    if not keep_warm:
                        self._idle()
            except Exception:
                pass # The actual speak request reports an actionable error.
        threading.Thread(target=warm,daemon=True).start()
    def _idle(self):
        timer=threading.Timer(120,lambda:self._expire(timer))
        timer.daemon=True;self.timer=timer;timer.start()
    def _expire(self,timer):
        with self.lock:
            if self.timer is timer:self.close()
    def speak(self,text,on_playing,on_level):
        with self.lock:
            self._active()
            process=self._start()
            watchdog=threading.Timer(120,process.kill);watchdog.start()
            try:
                process.stdin.write(json.dumps({"text":text})+'\n');process.stdin.flush()
                for line in process.stdout:
                    event=json.loads(line)
                    if event.get("error"):raise RuntimeError(event["error"])
                    if event.get("phase")=="playing":on_playing()
                    if "level" in event:on_level(event["level"])
                    if event.get("done"):return
                raise RuntimeError("Voice worker stopped")
            finally:
                watchdog.cancel();self._idle()
    def close(self):
        with self.lock:
            self._active()
            if self.process is not None:
                if self.process.poll() is None:
                    self.process.kill();self.process.wait(timeout=3)
                self.process=None


class ListenService:
    """Persistent local Whisper worker; the microphone opens per request."""
    def __init__(self):
        self.lock=threading.RLock()
        self.process=None
    def _start(self):
        if self.process is not None and self.process.poll() is None:
            return self.process
        self.process=subprocess.Popen([sys.executable,str(Path(__file__).with_name("neural_stt.py")),
            "--provider","local","--serve"],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,
            text=True,encoding="utf-8",creationflags=subprocess.CREATE_NO_WINDOW)
        watchdog=threading.Timer(120,self.process.kill);watchdog.start()
        try:
            event=json.loads(self.process.stdout.readline())
            if not event.get("ready"):
                raise RuntimeError(event.get("error","Local speech failed to load"))
        finally:
            watchdog.cancel()
        return self.process
    def prepare(self):
        def warm():
            try:
                with self.lock:
                    self._start()
            except Exception:
                pass
        threading.Thread(target=warm,daemon=True).start()
    def listen(self,on_ready,on_processing,on_level,timeout=6,pause_seconds=DEFAULT_PAUSE_SECONDS):
        with self.lock:
            process=self._start()
            watchdog=threading.Timer(120,process.kill);watchdog.start()
            try:
                process.stdin.write(json.dumps({
                    "type":"listen", "timeout":timeout, "pause":pause_seconds,
                })+'\n');process.stdin.flush()
                text=""
                for line in process.stdout:
                    event=json.loads(line)
                    if event.get("error"):raise RuntimeError(event["error"])
                    if event.get("ready"):on_ready()
                    if event.get("phase")=="transcribing":on_processing()
                    if "level" in event:on_level(event["level"])
                    if "text" in event:text=event["text"]
                    if event.get("done"):return text
                raise RuntimeError("Speech worker stopped")
            except Exception:
                self.close()
                raise
            finally:
                watchdog.cancel()
    def close(self):
        with self.lock:
            if self.process is not None:
                if self.process.poll() is None:
                    self.process.kill();self.process.wait(timeout=3)
                self.process=None


_voice=VoiceService()
_listen=ListenService()


def prepare(provider="local", keep_warm=False):
    if provider=="local":_voice.prepare(keep_warm=keep_warm)


def prepare_listen(provider="local"):
    if provider=="local":_listen.prepare()


def close():
    _voice.close()
    _listen.close()
