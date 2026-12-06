# Jen v1 capabilities

This is the native build's command and action surface. The source of truth is
[`backend/capabilities.py`](backend/capabilities.py); the root README's command
table is the older beta/reference list.

Print the live catalog from code:

```powershell
native/.venv/Scripts/python.exe native/backend/capabilities.py
```

## How a request is routed

1. **Deterministic shortcuts** handle complete, unambiguous commands with no
   model: known app launch, brightness, local time/date, media transport,
   volume, common clipboard/key shortcuts and screenshots.
2. **Stable knowledge** (definitions, explanations, math, coding help, grammar
   and general facts) is answered directly by the local model with no lookup
   tool exposed. A search outage cannot turn "what is a dicot?" into "I could
   not find that."
3. **Live questions** (weather, news, prices, sports, travel, changing facts)
   are looked up by Jen itself and then summarized. The model does not choose
   whether to search.
4. **Actions** give the model the enabled tool schemas. It may make up to three
   tool calls in order (type + Enter, open + search, resume + volume). A model
   that claims an action without calling a tool gets one forced retry, then
   fails honestly.
5. **Follow-ups** reuse the immediately preceding lookup/tool context. After a
   weather answer, "and in Delhi?" runs the weather tool again for Delhi, and
   the earlier turn is included in the synthesis context. Other follow-ups use
   the recent conversation history.

## Ready commands

| Area | Examples | Tool |
| --- | --- | --- |
| Knowledge | "what is the meaning of a dicot?", "explain recursion", "what's 18% of 240?" | direct local answer, no tool |
| Conversation | "hello", "thank you", "what can you do?" | direct local answer, no tool |
| Apps | "open Notepad", "launch Chrome", "start Settings", "open Word", "open browser" | `open_app` |
| Search | "google mechanical keyboards" | `google_search` |
| Music | "play God's Plan by Drake", "play Bohemian Rhapsody" | `play_music` (YouTube first result, autoplay) |
| Media | "pause", "resume music", "play music", "next track", "previous song", "stop the music" | `media_control` |
| Volume | "volume up", "louder", "volume down", "quieter", "mute", "unmute" | `volume_control` |
| Brightness | "brightness up", "brighter", "brightness down", "dimmer" | `brightness_control` |
| Windows | "minimize Chrome", "maximize Notepad", "focus Spotify", "close Notepad" | `window_control` |
| Screenshot | "take a screenshot", "capture the screen" | `screenshot` |
| Clipboard | "copy", "paste", "cut" | `clipboard` |
| Shortcuts | "undo", "redo", "save", "new tab", "close tab", "refresh", "find", "show desktop" | `keyboard_shortcut` |
| Dictation | "type hello world", "write ..." | `dictate` |
| Keys | "press enter", "press space", "press escape", "press up" | `press_key` |
| Time | "what time is it", "what's the date", "what day is it" | deterministic `local_time` |
| Weather | "what's the weather", "weather in Paris" | `weather` |
| Live lookup | "price of bitcoin", "who won the match", "latest AI news" | `web_search` |
| Memory | "remember that I prefer dark mode", "what's my name?" | `remember_fact` + context |
| Follow-up | "and in Delhi?" after a weather answer | reuses `weather` + prior context |

> "Ready" means the capability is registered, has a schema, and passes dry-run
> and routing tests. A live pass covered app launch, focus/minimize/maximize/
> close, clipboard, shortcuts, dictation, keys, screenshot, brightness, volume,
> media keys, time, memory and the power block. Actual browser opening for
> `play_music` was not automated; it was resolved to a verified YouTube video ID.

`play_music` resolves the first YouTube result for the named song and opens the
watch URL with `autoplay=1` in the default browser. Browser autoplay policy can
leave it paused; the correct video is still open. Bare “play music” and “resume
music” are media transport, not a song lookup. Spotify and Apple Music are not
integrated yet.

## Sensitive commands

`power_control` covers lock, sleep, hibernate, restart and shutdown. It is
hidden from the model by default. Expose it with `JEN_ALLOW_POWER=1` on the
process that launches Jen:

```powershell
$env:JEN_ALLOW_POWER = "1"
pnpm dev:native
```

A persisted settings toggle is still pending. Do not treat the environment
variable as the final user-facing protection.

## Focus-sensitive commands

`clipboard`, `keyboard_shortcut`, `dictate` and `press_key` operate on the
foreground application. Before one runs, the native shell hides the dashboard
so the keystroke lands in the user's previous app. This is most reliable when
the request starts from the wake word or `Ctrl+Shift+R`; the orb never takes
focus. Live verification on mixed foreground/background setups is still
required.

## Privacy boundary

Local LLM inference, memory and stable-knowledge answers stay on the PC.
`web_search` sends only the query to Google News RSS and Wikipedia; named-city
weather sends the place name to Open-Meteo. Nothing is saved by those lookups.
Online speech remains a separate, explicit opt-in.

## Not in native v1

- Follow-up listening is implemented (up to two chained turns); arbitrary stateful task tracking beyond the last live lookup and recent conversation history is not.
- Screen understanding or reading another app's contents.
- Account integrations (calendar, mail, messaging).
- Cloud models and cloud speech as the default.
- Voice barge-in during TTS. Ctrl+Shift+R can interrupt, but the wake phrase
  during a reply is not wired yet; it needs a cancellable backend/TTS path.
- Autonomous workflows beyond three bounded tool calls.
- Code signing and a persisted sensitive-command toggle; power is currently an environment flag.

## Conversation and wake controls

- **End silence** (default 2.8 s, Settings → Voice): how long the recorder waits
  after speech before finalizing. Increase it for a deliberate, pause-heavy speaker.
- **Follow-up** (Settings → Voice): after a voice reply, listen for a follow-up
  without the wake word. The wait is 4–15 seconds; at most two follow-ups chain.
  A timeout ends quietly and rearms Hey Jen. Elliptical weather follow-ups reuse
  the previous place until a new one is supplied.
- **Wake tuning** (Settings → Wake word): sensitivity presets plus editable peak
  threshold, support threshold and support-frame count. The persistent wake
  worker applies changed thresholds on the next resume.
- **Compound actions**: up to three tool calls in order. A failed tool stops the
  chain and reports the failure.

## Performance defaults

The installed Vulkan llama.cpp runtime is preferred and fully offloads the
local model; if it cannot start, Jen falls back to CPU. Startup preloads the
model, primes its KV cache with the action prompt/tool schemas, prewarms Kokoro
(when Speak replies is on) and starts the persistent local Whisper worker.
`JEN_GPU_LAYERS=0` forces CPU; `JEN_LLAMA_SERVER` and `JEN_GPU_LAYERS` override
the runtime and offload count. The wake listener still starts a fresh Python
process per turn, and its Whisper model is loaded after capture; that is the
next latency target.

## Persistence

Speech mode, speak replies, wake enable/sensitivity/thresholds, end-of-speech
silence, follow-up enable/wait, sounds, animation, the global shortcut,
the **open chat on launch** option and all appearance controls are saved to
`%LOCALAPPDATA%/Jen/native/settings.json` (`JEN_SETTINGS_PATH` overrides the
path). `--no-wake` and `--still` are session-only overrides and
do not rewrite the saved preference.

## Adding a capability

1. Add one `Capability` entry in `native/backend/capabilities.py` with a
   description, JSON schema, category and risk.
2. Reuse a sidecar executor with `_delegate("tool_name")`, or add a native
   executor that checks `ctx.dry_run` before touching Windows.
3. Add the example to this file and a dry-run test to
   `tests/test_native_backend.py`.
4. Verify the real action manually; dry-run tests cannot prove focus, window
   targeting or hardware behavior.
