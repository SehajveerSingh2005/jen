"""Native process boundary and bounded flow; no real OS actions or network."""
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest
from client import ChatResult, ToolCall
from memory import MemoryStore
from native.backend.flow import Assistant, fast_route
from native.backend.runtime import LocalModel
from native.backend import speech
from io import StringIO

REPO = Path(__file__).resolve().parents[1]

class FakeClient:
    def __init__(self, *results):
        self.results = iter(results)
        self.calls = []
    def chat(self, messages, **kwargs):
        self.calls.append((messages, kwargs))
        return next(self.results)

@pytest.mark.parametrize("text", ["open notepad", "please open calculator", "launch Chrome!", "brightness up", "what time is it?"])
def test_exact_commands_never_load_a_model(mem, text):
    def forbidden():
        pytest.fail("An exact shortcut must not load the model")
    assistant = Assistant(mem, forbidden, lambda *_: None, dry_run=True)
    assert assistant.process(text)[0:3:2] == (True, "shortcut")

@pytest.mark.parametrize("text", ["don't open notepad", "how do I open notepad?", "open notepad and then Chrome", "open notepad.exe & calc", "open cmd", "what does open notepad mean"])
def test_questions_negation_and_compound_requests_are_not_shortcuts(text):
    assert fast_route(text) is None

def test_answers_keep_session_context_without_persisting_history(tmp_path):
    db = str(tmp_path / "facts.sqlite")
    memory = MemoryStore(db)
    client = FakeClient(ChatResult(text="Hi."), ChatResult(text="We just said hello."))
    assistant = Assistant(memory, lambda: client, lambda *_: None)
    assert assistant.process("hello")[0]
    assert assistant.process("what did I just say?")[0]
    assert {"role": "assistant", "content": "Hi."} in client.calls[1][0]
    memory.close()
    reopened = MemoryStore(db)
    assert reopened.recent_turns() == []
    reopened.close()

def test_compound_commands_have_deterministic_two_step_routes():
    from native.backend.flow import fast_routes
    assert [(call.name, call.arguments) for call in fast_routes("type hello world and press enter")] == [
        ("dictate", {"text": "hello world"}), ("press_key", {"key": "enter"}),
    ]
    assert [(call.name, call.arguments) for call in fast_routes("resume music and turn the volume up")] == [
        ("media_control", {"action": "resume"}), ("volume_control", {"action": "up"}),
    ]
    assert [(call.name, call.arguments) for call in fast_routes("open chrome and search mechanical keyboards")] == [
        ("open_app", {"app": "chrome"}), ("google_search", {"query": "mechanical keyboards"}),
    ]


@pytest.mark.parametrize("text,name,arguments", [
    ("open notepad", "open_app", {"app": "notepad"}),
    ("open word", "open_app", {"app": "word"}),
    ("open browser", "open_app", {"app": "browser"}),
    ("pause the music", "media_control", {"action": "pause"}),
    ("next track", "media_control", {"action": "next"}),
    ("resume music", "media_control", {"action": "resume"}),
    ("continue music", "media_control", {"action": "resume"}),
    ("play music", "media_control", {"action": "play"}),
    ("play god's plan by drake", "play_music", {"song": "god's plan by drake"}),
    ("volume up", "volume_control", {"action": "up"}),
    ("mute", "volume_control", {"action": "mute"}),
    ("what time is it?", "local_time", {}),
    ("what is the current date?", "local_time", {}),
    ("take a screenshot", "screenshot", {}),
])
def test_common_commands_have_deterministic_fast_routes(text, name, arguments):
    call = fast_route(text)
    assert call is not None
    assert (call.name, call.arguments) == (name, arguments)


def test_capability_catalog_is_the_single_tool_surface(monkeypatch):
    from native.backend import capabilities
    monkeypatch.delenv("JEN_ALLOW_POWER", raising=False)
    names = {schema["function"]["name"] for schema in capabilities.schemas()}
    assert {
        "open_app", "media_control", "volume_control", "brightness_control",
        "window_control", "screenshot", "clipboard", "web_search", "weather",
        "remember_fact",
    } <= names
    assert "power_control" not in names
    assert "power_control" in {
        schema["function"]["name"] for schema in capabilities.schemas(allow_sensitive=True)
    }


def test_definition_is_stable_knowledge_not_a_live_lookup():
    from native.backend.flow import _is_stable_knowledge, _needs_live_lookup
    assert _is_stable_knowledge("what is the meaning of a dicot?")
    assert not _needs_live_lookup("what is the meaning of a dicot?")
    assert _is_stable_knowledge("explain recursion")
    assert not _is_stable_knowledge("what is the price of bitcoin?")
    assert _needs_live_lookup("what is the price of bitcoin?")


def test_definition_answers_directly_even_with_poisoned_history(mem):
    mem.add_turn("user", "what is the meaning of a")
    mem.add_turn("assistant", "I couldn't find an answer in those results.")
    client = FakeClient(ChatResult(text="A dicot is a flowering plant with two seed leaves."))
    assistant = Assistant(mem, lambda: client, lambda *_: None)
    ok, reply, route = assistant.process("what is the meaning of a dicot")
    assert ok and route == "model"
    assert "two seed leaves" in reply
    assert client.calls[0][1]["tools"] is None
    assert all(
        "couldn't find" not in message["content"]
        for message in client.calls[0][0]
        if message["role"] == "assistant"
    )


def test_weather_followup_reuses_the_lookup_and_changes_location(mem, monkeypatch):
    from native.backend import capabilities
    calls = []
    def lookup(_ctx, name, arguments, **_kwargs):
        calls.append((name, arguments))
        return capabilities.ToolResult(True, f"Sunny in {arguments.get('location')}")
    monkeypatch.setattr(capabilities, "execute", lookup)
    assistant = Assistant(mem, lambda: pytest.fail("weather should not load the model"),
        lambda *_: None)
    assert assistant.process("how's the weather in chd?")[0]
    assert assistant.process("and in Delhi?")[0]
    assert calls == [
        ("weather", {"location": "chd"}),
        ("weather", {"location": "Delhi"}),
    ]


def test_a_non_followup_turn_clears_the_lookup_context(mem, monkeypatch):
    from native.backend import capabilities
    calls = []
    monkeypatch.setattr(
        capabilities, "execute",
        lambda _ctx, name, arguments, **_kwargs: calls.append((name, arguments))
        or capabilities.ToolResult(True, "ok"),
    )
    assistant = Assistant(mem, lambda: pytest.fail("no model needed"),
        lambda *_: None)
    assistant.process("weather in Paris?")
    assert assistant.last_lookup == ("weather", {"location": "Paris"})
    assistant.process("what time is it?")
    assert assistant.last_lookup is None
    assert calls == [("weather", {"location": "Paris"}), ("local_time", {})]


def test_live_question_uses_jen_owned_lookup_then_synthesizes(mem, monkeypatch):
    from native.backend import capabilities
    lookups = []
    def lookup(_ctx, name, arguments, **_kwargs):
        lookups.append((name, arguments))
        return capabilities.ToolResult(True, "Paris: 12 C, cloudy", needs_llm=True)
    monkeypatch.setattr(capabilities, "execute", lookup)
    client = FakeClient(ChatResult(text="It is 12 degrees and cloudy in Paris."))
    assistant = Assistant(mem, lambda: client, lambda *_: None)
    ok, reply, route = assistant.process("what is the weather in Paris?")
    assert ok and route == "lookup"
    assert lookups == [("weather", {"location": "Paris"})]
    assert client.calls[0][1]["tools"] is None


def test_local_weather_never_loads_the_model(mem, monkeypatch):
    from native.backend import capabilities
    monkeypatch.setattr(
        capabilities, "execute",
        lambda *_a, **_k: capabilities.ToolResult(True, "It's sunny.", speak=True),
    )
    assistant = Assistant(
        mem, lambda: pytest.fail("weather must not load the model"),
        lambda *_: None,
    )
    ok, reply, route = assistant.process("what's the weather?")
    assert ok and reply == "It's sunny." and route == "lookup"


def test_live_routing_prefers_weather_and_extracts_places():
    from native.backend.flow import _lookup_query
    assert _lookup_query("what is the weather in Paris tomorrow?") == (
        "weather", {"location": "Paris"}
    )
    assert _lookup_query("what's the weather") == ("weather", {})
    assert _lookup_query("bitcoin price") == (
        "web_search", {"query": "bitcoin price"}
    )


def test_web_search_combines_news_and_reference_without_duplicates(cfg, mem, monkeypatch):
    from native.backend import capabilities
    monkeypatch.setattr(
        capabilities, "_news_results",
        lambda _query: [{"title": "News A", "snippet": "fresh"}],
    )
    monkeypatch.setattr(
        capabilities, "_wiki_results",
        lambda _query: [{"title": "News A", "snippet": "duplicate"}, {"title": "Reference B", "snippet": "stable"}],
    )
    ctx = capabilities.ExecutorContext(cfg, mem, lambda _: None, dry_run=False)
    result = capabilities.execute(ctx, "web_search", {"query": "live question"})
    assert result.ok and result.needs_llm
    assert result.message.count("News A:") == 1
    assert "Reference B" in result.message


def test_play_music_opens_the_resolved_youtube_video_with_autoplay(cfg, mem, monkeypatch):
    from native.backend import capabilities
    opened = []
    monkeypatch.setattr(capabilities, "_youtube_video_id", lambda _song: "m1a_GqJf02M")
    monkeypatch.setattr(capabilities.webbrowser, "open", lambda url: opened.append(url))
    ctx = capabilities.ExecutorContext(cfg, mem, lambda _: None, dry_run=False)
    result = capabilities.execute(ctx, "play_music", {"song": "God's Plan by Drake"})
    assert result.ok
    assert opened == ["https://www.youtube.com/watch?v=m1a_GqJf02M&autoplay=1"]
    assert "God's Plan by Drake" in result.message


def test_action_requests_expose_and_execute_one_capability(mem, monkeypatch):
    from native.backend import capabilities
    executed = []
    def run(_ctx, name, arguments, **_kwargs):
        executed.append((name, arguments))
        return capabilities.ToolResult(True, "Opened notepad.")
    monkeypatch.setattr(capabilities, "execute", run)
    client = FakeClient(ChatResult(tool_calls=[ToolCall("open_app", {"app": "notepad"})]))
    assistant = Assistant(mem, lambda: client, lambda *_: None)
    ok, reply, route = assistant.process("please open notepad for me")
    assert ok and reply == "Opened notepad." and route == "model"
    assert executed == [("open_app", {"app": "notepad"})]
    visible = {schema["function"]["name"] for schema in client.calls[0][1]["tools"]}
    assert "open_app" in visible and "power_control" not in visible


def test_focus_tools_hide_the_dashboard_first(cfg, mem, monkeypatch):
    from native.backend import capabilities
    import tools as windows_tools
    events = []
    monkeypatch.setattr(windows_tools, "execute", lambda *_a, **_k: windows_tools.ToolResult(True, "Done."))
    ctx = capabilities.ExecutorContext(cfg, mem, events.append, dry_run=False)
    result = capabilities.execute(ctx, "clipboard", {"action": "copy"})
    assert result.ok
    assert events == [{"status": "hide"}]


def test_capability_validation_rejects_unknown_values(cfg, mem):
    from native.backend import capabilities
    ctx = capabilities.ExecutorContext(cfg, mem, lambda _: None, dry_run=True)
    assert not capabilities.execute(ctx, "media_control", {"action": "dance"}).ok
    assert not capabilities.execute(ctx, "open_app", {}).ok
    assert not capabilities.execute(ctx, "not_a_tool", {}).ok


def test_model_cannot_claim_an_action_without_execution(mem):
    client = FakeClient(
        ChatResult(text="I've opened Chrome."),
        ChatResult(text="I've opened Chrome."),
    )
    assistant = Assistant(mem, lambda: client, lambda *_: None)
    assert assistant.process("could you get my browser?")[0] is False
    assert len(client.calls) == 2, "one forced retry before failing honestly"

def test_multiple_actions_execute_in_order(mem, monkeypatch):
    from native.backend import capabilities
    calls = [ToolCall("open_app", {"app": "notepad"}), ToolCall("open_app", {"app": "chrome"})]
    executed = []
    monkeypatch.setattr(
        capabilities, "execute",
        lambda _ctx, name, arguments, **_k: executed.append((name, arguments))
        or capabilities.ToolResult(True, f"Opened {arguments['app']}"),
    )
    assistant = Assistant(mem, lambda: FakeClient(ChatResult(tool_calls=calls)), lambda *_: None)
    ok, reply, route = assistant.process("open notepad and chrome")
    assert ok and route == "model"
    assert executed == [("open_app", {"app": "notepad"}), ("open_app", {"app": "chrome"})]
    assert reply == "Opened notepad Opened chrome"


def test_too_many_actions_are_rejected_before_execution(mem, monkeypatch):
    from native.backend import capabilities
    calls = [ToolCall("open_app", {"app": "notepad"}) for _ in range(4)]
    executed = []
    monkeypatch.setattr(
        capabilities, "execute",
        lambda *a, **k: executed.append(True) or capabilities.ToolResult(True, "done"),
    )
    assistant = Assistant(mem, lambda: FakeClient(ChatResult(tool_calls=calls)), lambda *_: None)
    assert assistant.process("open all the things")[0] is False
    assert executed == []

def test_model_cannot_execute_an_unavailable_tool(mem):
    client = FakeClient(ChatResult(tool_calls=[ToolCall("power_control", {"action": "shutdown"})]))
    assert Assistant(mem, lambda: client, lambda *_: None).process("shut down the PC")[0] is False

@pytest.mark.parametrize("text", ["my name is Pat", "don't remember my name", "do not remember this"])
def test_memory_requires_an_explicit_affirmative_request(mem, text):
    client = FakeClient(ChatResult(tool_calls=[ToolCall("remember_fact", {"key": "name", "value": "Pat"})]))
    assert Assistant(mem, lambda: client, lambda *_: None).process(text)[0] is False
    assert mem.facts() == []

def test_fact_persistence_is_explicit(mem):
    client = FakeClient(ChatResult(tool_calls=[ToolCall("remember_fact", {"key": "name", "value": "Pat"})]))
    assert Assistant(mem, lambda: client, lambda *_: None).process("remember my name is Pat")[0]
    assert mem.facts() == [("name", "Pat")]

def test_uninstalled_app_is_not_reported_as_opened(mem, monkeypatch):
    import tools
    def unavailable(_):
        raise OSError("not installed")
    monkeypatch.setattr(os, "startfile", unavailable, raising=False)
    monkeypatch.setattr(tools, "_resolve_app_candidates", lambda _: ["missing.exe"])
    assert Assistant(mem, lambda: None, lambda *_: None).process("open notepad")[0] is False

def test_missing_local_runtime_is_actionable(tmp_path, monkeypatch):
    monkeypatch.setenv("JEN_MODEL", str(tmp_path / "missing.gguf"))
    monkeypatch.setenv("JEN_LLAMA_SERVER", str(tmp_path / "missing.exe"))
    with pytest.raises(Exception, match="JEN_MODEL"):
        LocalModel(tmp_path, lambda *_: None).get()

def test_speech_text_uses_stdin_without_entering_the_script(monkeypatch):
    seen = {}
    def fake_capture(args, **kwargs):
        seen.update(args=args, **kwargs)
    monkeypatch.setattr(speech, "capture", fake_capture)
    text = "Hello; $(Start-Process calc) 👋"
    speech.speak(text, provider="online")
    assert json.loads(seen["input_text"])["text"] == text
    assert text not in " ".join(seen["args"])

def test_online_speech_is_never_selected_implicitly(monkeypatch):
    calls=[]
    listened=[]
    monkeypatch.setattr(speech, "capture", lambda args,*_a,**_k:calls.append(args) or "hello")
    monkeypatch.setattr(speech._listen, "listen", lambda *_a, **_k: listened.append("local") or "hello")
    local=[]
    monkeypatch.setattr(speech._voice, "speak", lambda *_:local.append(True))
    assert speech.listen() == "hello"
    speech.speak("Hi")
    assert local == [True] and listened == ["local"]
    speech.listen(provider="online")
    assert "online" in calls[-1] and "--pause" in calls[-1]

def test_typo_in_speech_provider_cannot_trigger_online_fallback():
    with pytest.raises(ValueError):
        speech.listen(provider="onlne")


def test_voice_worker_is_reused_and_forwards_playback_levels(monkeypatch):
    class Process:
        def __init__(self):
            self.stdin = StringIO()
            self.stdout = iter(['{"ready":true}\n', '{"phase":"playing"}\n',
                '{"level":0.7}\n', '{"done":true}\n', '{"done":true}\n'])
            self.killed = False
        def poll(self): return 0 if self.killed else None
        def kill(self): self.killed = True
        def wait(self, **_): return 0
    # readline is needed only for startup; iteration then continues on the same pipe.
    class Pipe:
        def __init__(self, lines): self.lines = lines
        def readline(self): return next(self.lines)
        def __iter__(self): return self.lines
    process = Process()
    process.stdout = Pipe(process.stdout)
    starts = []
    monkeypatch.setattr(speech.subprocess, "Popen", lambda *_a, **_k: starts.append(True) or process)
    service = speech.VoiceService()
    playing, levels = [], []
    try:
        service.speak("First", lambda: playing.append(True), levels.append)
        service.speak("Second", lambda: playing.append(True), levels.append)
        assert starts == [True] and playing == [True] and levels == [.7]
        assert [json.loads(s)["text"] for s in process.stdin.getvalue().splitlines()] == ["First", "Second"]
    finally:
        service.close()
    assert process.killed

def test_local_stt_worker_is_reused_and_forwards_transcripts(monkeypatch):
    class Process:
        def __init__(self):
            self.stdin = StringIO()
            self.stdout = iter([
                '{"ready":true}\n',
                '{"ready":true}\n', '{"phase":"transcribing"}\n',
                '{"level":0.4}\n', '{"text":"open chrome","done":true}\n',
                '{"ready":true}\n', '{"phase":"transcribing"}\n',
                '{"level":0.5}\n', '{"text":"pause","done":true}\n',
            ])
            self.killed = False
        def poll(self): return 0 if self.killed else None
        def kill(self): self.killed = True
        def wait(self, **_): return 0
    class Pipe:
        def __init__(self, lines): self.lines = iter(lines)
        def readline(self): return next(self.lines)
        def __iter__(self): return self.lines
    process = Process()
    process.stdout = Pipe(process.stdout)
    starts = []
    monkeypatch.setattr(speech.subprocess, "Popen", lambda *_a, **_k: starts.append(True) or process)
    service = speech.ListenService()
    ready, processing, levels = [], [], []
    try:
        assert service.listen(lambda: ready.append(True), lambda: processing.append(True), levels.append) == "open chrome"
        assert service.listen(lambda: ready.append(True), lambda: processing.append(True), levels.append) == "pause"
        assert starts == [True], "one Whisper worker must serve both requests"
        assert ready == [True, True] and processing == [True, True]
        assert levels == [.4, .5]
        assert process.stdin.getvalue().count('"listen"') == 2
    finally:
        service.close()
    assert process.killed

def test_microphone_adapter_signals_readiness_and_releases_the_device(monkeypatch):
    import speech_recognition as sr
    import sounddevice as sd
    from native.backend.neural_stt import capture_audio
    events=[]
    class Device:
        def start(self): events.append("started")
        def read(self, frames): return b'\0'*(frames*2),False
        def stop(self): events.append("stopped")
        def close(self): events.append("closed")
    monkeypatch.setattr(sd,"RawInputStream",lambda **_:Device())
    monkeypatch.setattr(sr.Recognizer,"adjust_for_ambient_noise",lambda *_a,**_k:None)
    def listen(_recognizer,source,**kwargs):
        events.append("recording")
        assert len(source.stream.read(1024))==2048
        assert kwargs["phrase_time_limit"]==18
        assert _recognizer.pause_threshold >= 1.5
        assert _recognizer.non_speaking_duration > 0
        return sr.AudioData(b'\0'*32000,16000,2)
    monkeypatch.setattr(sr.Recognizer,"listen",listen)
    captured=capture_audio(lambda:events.append("ready"))
    assert captured.sample_rate==16000
    assert events==["started","ready","recording","stopped","closed"]


def test_local_capture_does_not_wait_for_whisper_to_load(monkeypatch, capsys):
    from native.backend import neural_stt
    events = []
    monkeypatch.setattr(sys, "argv", ["neural_stt.py"])
    monkeypatch.setattr(neural_stt, "local_model", lambda: pytest.fail("Whisper loaded before capture"))
    def capture(ready, _levels, **_kwargs):
        events.append("capture")
        ready()
        return "audio"
    def recognize(audio, provider, model):
        assert events == ["capture"] and audio == "audio" and model is None
        return "open Chrome"
    monkeypatch.setattr(neural_stt, "capture_audio", capture)
    monkeypatch.setattr(neural_stt, "recognize_audio", recognize)
    neural_stt.main()
    output = [json.loads(line) for line in capsys.readouterr().out.splitlines()]
    assert output == [{"ready": True}, {"phase": "transcribing"}, {"text": "open Chrome"}]

def test_short_command_is_not_dropped_by_a_second_speech_probability_filter():
    from types import SimpleNamespace
    from native.backend.neural_stt import transcribe
    class Model:
        def transcribe(self, audio, **kwargs):
            assert kwargs["vad_filter"] is False
            assert kwargs["no_speech_threshold"] is None
            return iter([SimpleNamespace(text=" Open Chrome.",no_speech_prob=.99)]),None
    assert transcribe("test-audio",Model())=="Open Chrome."

def test_silent_audio_does_not_reach_whisper():
    import speech_recognition as sr
    from native.backend.neural_stt import recognize_audio
    class Forbidden:
        def transcribe(self,*_a,**_k): pytest.fail("Don't decode silence")
    assert recognize_audio(sr.AudioData(b'\0'*32000,16000,2),model=Forbidden())==""

def test_quiet_online_audio_gets_the_same_bounded_gain(monkeypatch):
    import speech_recognition as sr
    import numpy as np
    from native.backend.neural_stt import recognize_audio
    seen = {}
    def google(_recognizer, audio, **_kwargs):
        seen["pcm"] = np.frombuffer(audio.get_raw_data(convert_rate=16000, convert_width=2), dtype="<i2")
        return "hello"
    monkeypatch.setattr(sr.Recognizer, "recognize_google", google)
    quiet = np.full(16000, 400, dtype="<i2").tobytes()
    assert recognize_audio(sr.AudioData(quiet, 16000, 2), provider="online") == "hello"
    assert int(np.max(np.abs(seen["pcm"]))) > 1000
    assert recognize_audio(sr.AudioData(b"\0" * 32000, 16000, 2), provider="online") == ""

def test_followup_timeout_ends_quietly(monkeypatch, capsys, tmp_path):
    from native.backend import main as bridge
    class Model:
        def get(self): return object()
        def active(self): pass
        def idle(self): pass
        def close(self): pass
    class Assistant:
        def __init__(self, *_a, **_k): pass
        def warmup(self): pass
        def process(self, *_a, **_k): pytest.fail("empty follow-up must not run inference")
    monkeypatch.setattr(bridge, "LocalModel", lambda *_a, **_k: Model())
    monkeypatch.setattr(bridge, "Assistant", Assistant)
    monkeypatch.setattr(bridge.speech, "listen", lambda *_a, **_k: "")
    monkeypatch.setattr(bridge.speech, "close", lambda: None)
    monkeypatch.setenv("JEN_DATA_DIR", str(tmp_path))
    monkeypatch.setattr(
        sys, "stdin",
        StringIO(json.dumps({
            "version": 1, "id": 1, "type": "listen",
            "speech": "local", "followup": True, "listen_timeout": 4,
        }) + "\n"),
    )
    bridge.main()
    events = [json.loads(line) for line in capsys.readouterr().out.splitlines()]
    assert any(event["type"] == "followup_empty" for event in events)
    assert not any(event["type"] == "error" for event in events)


def test_followup_transcript_runs_a_normal_turn(monkeypatch, capsys, tmp_path):
    from native.backend import main as bridge
    class Model:
        def get(self): return object()
        def active(self): pass
        def idle(self): pass
        def close(self): pass
    class Assistant:
        def __init__(self, *_a, **_k): pass
        def warmup(self): pass
        def process(self, text):
            assert text == "what time is it"
            return True, "It's noon.", "model"
    monkeypatch.setattr(bridge, "LocalModel", lambda *_a, **_k: Model())
    monkeypatch.setattr(bridge, "Assistant", Assistant)
    monkeypatch.setattr(bridge.speech, "listen", lambda *_a, **_k: "what time is it")
    monkeypatch.setattr(bridge.speech, "speak", lambda *_a, **_k: None)
    monkeypatch.setattr(bridge.speech, "close", lambda: None)
    monkeypatch.setenv("JEN_DATA_DIR", str(tmp_path))
    monkeypatch.setattr(
        sys, "stdin",
        StringIO(json.dumps({
            "version": 1, "id": 1, "type": "listen",
            "speech": "local", "followup": True, "listen_timeout": 4,
        }) + "\n"),
    )
    bridge.main()
    events = [json.loads(line) for line in capsys.readouterr().out.splitlines()]
    assert any(event["type"] == "transcript" and event["text"] == "what time is it" for event in events)
    assert any(event["type"] == "reply" and event["text"] == "It's noon." for event in events)
    assert any(event["type"] == "done" and event["ok"] for event in events)
    assert not any(event["type"] == "followup_empty" for event in events)


def test_wake_debounce_and_phrase_stripping():
    from native.backend.wake_word import triggered,strip_wake
    assert not triggered([0,.9,0,0])
    assert triggered([0,.6,.4,0])
    assert strip_wake("Hey Jen, open Chrome.")=="open Chrome."
    assert strip_wake("agent pause music")=="pause music"
    assert strip_wake("pigeon pause music")=="pause music"
    assert strip_wake("Okay, hey Jen, pause.")=="pause."
    assert strip_wake("Hey John, what time is it?")=="what time is it?"
    assert strip_wake("generate a list")=="generate a list"


def test_wake_thresholds_are_explicit_and_tunable():
    from native.backend.wake_word import triggered
    assert triggered([.6, .4, 0], peak=.55, frame=.35, frames=2)
    assert not triggered([.5, .4, 0], peak=.55, frame=.35, frames=2)
    assert triggered([.6, 0, 0], peak=.55, frame=.35, frames=1)
    assert not triggered([.6, 0, 0], peak=.55, frame=.35, frames=2)


def test_one_word_commands_survive_transcript_punctuation():
    assert fast_route("pause.").name == "media_control"
    assert fast_route("pause music.").arguments == {"action": "pause"}
    assert fast_route("mute!").arguments == {"action": "mute"}
    assert fast_route("open notepad.").arguments == {"app": "notepad"}

def test_json_protocol_recovers_then_runs_shortcuts(tmp_path):
    payload = '\n'.join(['{broken',
        json.dumps({"version": 1, "id": 1, "type": "text", "text": "open notepad", "speak": False}),
        json.dumps({"version": 1, "id": 2, "type": "text", "text": "what time is it?", "speak": False}),
    ]) + '\n'
    result = subprocess.run([sys.executable, str(REPO / "native/backend/main.py"), "--dry-run"],
        input=payload, text=True, capture_output=True, timeout=10,
        env={**os.environ, "JEN_DATA_DIR": str(tmp_path)})
    assert result.returncode == 0, result.stderr
    events = [json.loads(line) for line in result.stdout.splitlines()]
    assert any(e["type"] == "error" for e in events)
    assert [(e["id"], e["route"]) for e in events if e["type"] == "reply"] == [(1, "shortcut"), (2, "shortcut")]
    assert not any("Loading" in e.get("text", "") for e in events)

def test_listening_state_waits_until_the_microphone_is_ready(monkeypatch):
    class Process:
        stdout = StringIO('{"ready":true}\n{"text":"hello"}\n')
        def wait(self, **_): return 0
        def poll(self): return 0
        def kill(self): pytest.fail("Finished worker must not be killed")
    monkeypatch.setattr(speech.subprocess, "Popen", lambda *_a, **_k: Process())
    ready = []
    assert speech.capture(["test-worker"], lambda: ready.append(True)) == "hello"
    assert ready == [True]

def test_model_idle_timer_is_cancelled_before_new_work(tmp_path):
    runtime = LocalModel(tmp_path, lambda *_: None)
    runtime.process = object()
    runtime.idle()
    timer = runtime.timer
    assert timer is not None and timer.interval == 120
    runtime.active()
    assert runtime.timer is None
    assert timer.finished.is_set()
    runtime._expire(timer)  # A timer already queued before cancellation is stale too.
    runtime.process = None
