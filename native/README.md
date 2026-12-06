# Jen native shell

First usable development slice toward Jen v1: Rune UI, liquid matrix orb, typed requests, click-to-talk, local speech output and a bounded local assistant core. The existing Tauri beta remains a separate application. A native one-folder backend and Inno Setup installer are now staged; code signing and the final public release process are still pending.

## Use the assistant

For a fresh checkout, prepare the project-local Python environment once:

```powershell
python -m venv native/.venv
native/.venv/Scripts/python.exe -m pip install -r native/requirements.txt
native/.venv/Scripts/python.exe native/setup-neural-speech.py
native/.venv/Scripts/python.exe native/setup-wake.py
```

This workspace already has that environment and both neural speech models. Missing models, speech assets and llama runtimes are installed automatically on first launch; the setup scripts above remain useful for an offline or pre-seeded development machine.

- Type a request and press Enter / Send. Start with `open notepad` or `what time is it?`.
- Click **Talk**, wait for **Listening…**, and say one request. Recording ends after the configured end silence (default 2.8 seconds, adjustable 1–5 s) or an 18-second utterance limit. The orb switches to Thinking during transcription and Speaking when playback begins.
- **Local speech** is the default: Whisper small.en on CPU with int8 computation and the local Kokoro `af_heart` neural voice. No recording or reply text goes to a speech service.
- **Online speech** explicitly opts into Google recognition (`en-IN`) and the earlier Edge `en-US-JennyNeural` voice. Recordings go to Google; reply text goes to Microsoft. AI inference and memory remain local. No local failure silently switches to online processing. Mode selection persists in `settings.json`.
- Enable **Hey Jen** for local wake detection using the existing `src-tauri/hey_jen.onnx` custom model. It runs as a persistent worker: Rust pauses it while Jen is thinking/speaking and resumes it immediately after the turn, so the wake model and its Whisper are not reloaded after every action. Detection stays armed while the main window is in the tray. Wake peak/support thresholds, support-frame count and the end-of-command pause are exposed in Settings and saved in `settings.json`; sensitivity presets fill those values. `--no-wake` is a session-only override.
- Wake capture uses the same open microphone and a 1.6-second in-memory pre-roll, preserving commands spoken immediately after “Hey Jen”. Only a triggered utterance is transcribed; in Online speech mode that utterance goes to Google. Background wake audio stays local and is not saved. `JEN_WAKE_MODEL` overrides the custom model path.
- **Stop** terminates the owned backend/model/speech process tree and discards late responses. It does not undo an action already executed. The next request reconnects.
- **Settings** opens the orb, voice, wake, shortcut and startup controls; **Chat** returns to the conversation. Both live in the same glass panel: a custom titlebar, a compact orb hero or transcript, one pill composer, and a two-pane settings screen.

Exact app-launch, brightness, time, media, volume and common keyboard requests skip inference. Other action requests use the local model with up to three ordered tool calls, plus one lookup-synthesis step. Stable knowledge is answered directly without exposing a lookup tool; live questions use a Jen-owned weather or web lookup instead of leaving search choice to the model.

Current capabilities: known app launch, browser search, named-song playback on YouTube (default browser, autoplay), media transport, volume, brightness, window control, screenshots, clipboard, keyboard shortcuts, dictation, key presses, local time, weather (including a named city), live web lookup, and explicit fact memory. “Resume music” maps to media resume; “play music” with no named song toggles current media; “play God's Plan by Drake” resolves the first YouTube result and opens it directly. Spotify and Apple Music integration are later work. Power commands are opt-in with `JEN_ALLOW_POWER=1` until a settings toggle exists. The full command list, examples and status live in [`CAPABILITIES.md`](CAPABILITIES.md); the source of truth is `native/backend/capabilities.py`. YouTube autoplay follows the default browser's media-autoplay policy; the correct video opens even if the browser starts it paused. Window control matches the best title, so multiple windows of the same app can be ambiguous; exact window/tab selection is a later refinement.

**End of speech** is configurable in Settings (`End silence`, default 2.8 s). **Follow-up** can keep listening for a configurable 4–15 second window after a voice reply, without requiring the wake word; it chains at most two follow-ups and ends quietly on a timeout. The prior turn stays in context, including elliptical live follow-ups such as weather in Chandigarh → “and in Delhi?”. **Compound actions** can call up to three tools in order, such as “type this and press enter”, “open Chrome and search this”, or “resume music and turn the volume up”. Voice barge-in during TTS is designed but not implemented yet; it needs a cancellable backend/TTS path that keeps the model loaded. Ctrl+Shift+R (the default, changeable in Settings) activates voice input globally; tray actions open the dashboard, start Talk, stop work or quit.

The model process starts with the app and preloads the local model in the background, so the first real request does not pay the cold load. It prefers the installed Vulkan runtime (`%LOCALAPPDATA%/Jen/native/llama-vulkan`, or the Tauri beta's `%APPDATA%/com.sehaj.jen/llama-vulkan`) and offloads the model to the GPU; if that fails to start it falls back to the CPU runtime. Set `JEN_GPU_LAYERS=0` to force CPU, or override `JEN_LLAMA_SERVER` / `JEN_GPU_LAYERS` explicitly. Startup also primes the model's KV cache with the action prompt/tool schemas and prewarms the local Kokoro voice and Whisper worker. After a request the model follows the existing two-minute idle release. Missing assets are downloaded automatically on first launch with SHA-256 verification and resumable partial files; existing Tauri Qwen/Vulkan files are reused. Override paths with `JEN_MODEL` / `JEN_LLAMA_SERVER` or `JEN_ASSET_DIR`. Loopback HTTP bypasses proxy environment settings and uses a per-process API key. Rust owns the backend process in a Windows kill-on-close job.

Recognition now uses [faster-whisper](https://github.com/SYSTRAN/faster-whisper); speech output uses [Kokoro ONNX](https://github.com/thewh1teagle/kokoro-onnx). These replace the first slice's small Vosk/Windows SAPI defaults. `JEN_WHISPER_MODEL` and `JEN_KOKORO_DIR` override asset locations. Downloads happen only during first-run setup; inference uses local files. Local Whisper now runs in a persistent worker prewarmed at startup; the microphone still opens only for an active request, so nothing listens while Jen is idle. The local Kokoro worker is also prewarmed at startup (when Speak replies is on), reuses its loaded model across turns, plays answers sentence by sentence, and releases after 120 seconds idle. Online speech remains one-shot Google/Edge. Microphone accuracy and noisy-room behavior still need real-user testing. The orb tracks actual assistant phases and measured microphone/playback RMS. Listening draws inward pulses through the fluid; speaking sends pulses outward. Simulation remains an appearance-preview option.

Short local utterances no longer pass through a second VAD and a blanket `no_speech_prob` cutoff after the recorder has detected speech. PCM input receives bounded gain and short silence padding; genuinely silent input is rejected before inference. Online recognition now receives the same bounded gain instead of the raw low-level array signal. Endpointing waits 2.8 seconds of silence by default (setting range 1–5 s), so a natural hesitation before the final word (for example, "the meaning of a … dicot") no longer truncates the transcript. This addresses the observed tail loss, but does not establish accuracy for every microphone or accent.

Wake prerequisites are the openWakeWord dependency and two shared ONNX feature files fetched by `setup-wake.py`. The custom head is reused directly, with balanced 0.50 peak / two supporting frames above 0.30 debounce. Settings also exposes Sensitive (0.35 / 0.20) and Strict (0.65 / 0.45), plus live wake score and raw microphone RMS. `native/.venv/Scripts/python.exe native/backend/wake_word.py --check` loads the real head/features and evaluates silence without opening a microphone. The custom model detects a synthesized phrase (peak 0.844), including an attenuated sample. An earlier real-user 20-second diagnostic missed spoken wake phrases (peak 0.0016, maximum raw microphone RMS 379), but live activation now works in the current setup; the discrepancy is still unexplained and thresholds have not been collapsed to match noise. The worker now stays loaded across turns, resumes immediately after actions, and exposes peak/support/frame-count controls; the old missed-after-action gap was dominated by process/model reload. If activation regresses, compare local transcription with wake scores without saving audio.

Wake transcripts strip “Hey Jen” and common near-miss transcriptions such as “agent” or “pigeon” before the command reaches the assistant. One-word commands like “pause” are normalized before shortcut matching, so trailing punctuation cannot prevent the media route.

The default data directory is `%LOCALAPPDATA%/Jen/native` (`JEN_DATA_DIR` overrides it); downloaded models and runtimes live under the same root. Only explicitly requested facts are persisted. Conversation transcripts and model context stay in memory for this session. Voice recordings are not saved. Source builds use `JEN_PYTHON` to select Python; the installer ships a PyInstaller onedir backend and needs no system Python.

Validation includes Python/Rust suites, real CPU inference (`4`, then a contextual follow-up yielding `12`) and local synthesis-to-recognition smoke checks. Tests use dry-run executors or fakes for OS actions. Native process cleanup is covered by a Windows job test. PyAV is pinned to 16.1.0 because version 19 removed a decoding argument used by faster-whisper 1.2.1.

## Tool architecture

`native/backend/capabilities.py` is the single command registry: name,
description, JSON-schema arguments, category, risk and executor. The model only
sees schemas whose capability is ready and allowed by risk. `native/backend/flow.py`
routes each turn through deterministic shortcuts, direct stable-knowledge
answers, Jen-owned live lookups, or up to three ordered tool calls. Unknown tools,
missing arguments and disallowed enum values are rejected before execution; a
tool never raises into the conversation.

The Windows executors are reused from the existing beta sidecar while native
replacements are validated. Focus-sensitive commands ask the Rust shell to hide
the dashboard first, then send the keystroke. Power commands are `SENSITIVE` and
hidden unless `JEN_ALLOW_POWER=1`.

Print the current catalog with:

```powershell
native/.venv/Scripts/python.exe native/backend/capabilities.py
```

## Development mode

From the repository root:

```powershell
pnpm dev:native
```

The first run builds the debug dependencies once. Subsequent Rust edits use incremental builds and automatically restart Jen. Backend `.py` edits restart the app without rebuilding Rust. This is a rebuild/restart loop, not Vite-style state-preserving hot replacement: in-session conversation and appearance edits reset on restart. The supervisor watches only source and Cargo files, so model downloads and Python caches do not trigger restarts. Dev mode respects **Window → open chat on launch**; add `pnpm dev:native -- --dashboard` to force the chat window open. Ctrl+C stops the app and its owned backend/model processes. `python native/dev.py --check` builds without opening a window. `JEN_PYTHON` overrides the interpreter; otherwise the app and supervisor prefer `native/.venv`.

Native Rust edits still require compilation. Release builds remain useful for performance measurements and distribution, but are not required for the edit/test loop. The original `pnpm tauri dev` workflow remains separate.

## Run on Windows

Requires Rust with the MSVC toolchain and Visual Studio C++ build tools.

```powershell
cargo run --release --manifest-path native/Cargo.toml
```

By default Jen starts in the tray without opening the chat window. Turn on **Window → open chat on launch** to open the 760 × 600 glass panel dashboard (minimum 700 × 520) at launch. `-- --dashboard` always opens the dashboard. Closing the dashboard hides it and keeps Jen alive in the tray; **Quit Jen** is in the tray menu. Talk, the global activation shortcut (Ctrl+Shift+R by default, configurable in Settings) or a detected wake phrase condenses the orb into view; 1.6 seconds after the turn it evaporates and hides. The original beta activation, success and error cues are embedded as PCM copies of the original assets, with a Sounds toggle in Settings. `--no-wake` disables background detection; `--orb-preview --no-wake` shows an idle benchmark orb. Measure the resting
shell with `powershell -File native/measure-idle.ps1 -Seconds 60`; the script
launches its own preview and stops that process afterward.

## Native release

The backend is packaged as a one-folder PyInstaller build, not onefile, so
speech DLLs and Kokoro/Whisper data remain visible and startup stays fast.

```powershell
native/.venv/Scripts/python.exe -m pip install -r native/requirements.txt -r native/requirements-build.txt
native/.venv/Scripts/python.exe native/build_release.py
```

`build_release.py` builds `jen-native.exe` and `backend/`, stages them under
`native/release/Jen`, and builds `native/dist/Jen-Setup-<version>.exe` with
Inno Setup. Use `--skip-cargo`, `--skip-backend` or `--no-installer` while
iterating. Set `INNO_SETUP` if `ISCC.exe` is not in the standard location.

The installer is deliberately small. On first launch Jen downloads the local
model, Whisper, Kokoro, wake features, and the Vulkan/CPU llama runtimes into
`%LOCALAPPDATA%\Jen\native` (about 3.5 GB total), reusing matching Tauri files
when present. The setup screen reports progress; each file is SHA-256 checked
and resume-capable, and setup checks free disk space before starting.
Builds are unsigned until SignPath is configured.

## Glass panel UI

The dashboard is a single glass surface rather than a form: 760 × 600 by default
(700 × 520 minimum), titled **Jen**, using the Jen logo on the taskbar, in
Alt+Tab and in the tray. It has a custom 64 pt titlebar with Rune-drawn Windows
caption buttons, the Jen logo, a lowercase `jen` wordmark and a small state word. Chat is
conversation-first and has **no orb**: the empty state is a centered editorial
hero that types through the action loop (`hey.` → `open something.` → `find
something.` → `play something.` → `type something.` → `or just ask.`) with a
thin accent cursor and two prompts, then a transcript. Motion off settles on
`hey.`. The composer is one pill with
the talk glyph, field and arrow send, plus clear chips for **Wake word**,
**Spoken replies** and **Speech Local/Online**. Settings is two-pane: a 140 px
liquid-orb preview with the phase list on the left, and scrollable Window / Orb /
Voice / Wake / Shortcuts / Preview sections on the right. No cards or shared rail.

The panel is flat smoked glass with a static dot lattice, the logo, the talk
glyph and the orb's own matrix carrying the glyph language. There are no
decorative rings around the orb. The page content unfolds from the top-right
Settings control. DWM rounds the outer frame and removes the pale border;
caption symbols follow the panel theme. The window keeps `WS_THICKFRAME` for
resize, snap and the window menu but drops `WS_CAPTION` after Rune installs its
custom frame, so DWM cannot composite a second, native set of caption buttons
under the drawn ones. The window uses the creation-time no-redirection-bitmap /
DirectComposition path and always presents whole frames so partial acrylic
presents never leave black boxes.

**True desktop blur is on the creation-time DirectComposition path.** The
dashboard window is created with `WindowOptions::no_redirection_bitmap` so
DirectComposition owns its pixels from the first frame, then asks DWM for
transient acrylic and extends the frame into the client area. This is the same
window route Rune's orb overlay uses; it is not a style change after the surface
exists. The dashboard also opts into **whole-frame presents** because partial
`Present1` damage rectangles turned the unpresented area black around controls
while DWM composited a translucent frame. The patches live in
[`vendor/rune`](vendor/rune/README.md) and are the only changes to the pinned
Rune copy.

Set `JEN_WINDOW_BLUR=0` before launch to force the solid panel. Without it, if
DWM rejects the backdrop, the panel keeps its opaque fill automatically. Live
verification is still required on the target machine.

### Test the window blur

1. Close any running Jen instance.
2. Run `pnpm dev:native -- --dashboard` from the repository root, or
   `cargo run --manifest-path native/Cargo.toml --features tooling -- --dashboard`.
3. Put a colourful wallpaper or window behind the panel.
4. Resize, maximize and restore the window; scroll Chat and Settings; switch
   between Chat and Settings.
5. Expected: the panel shows blurred desktop content, no grey/white flash, and
   no black boxes while scrolling or switching pages.
6. If it looks wrong, close it and retry with `JEN_WINDOW_BLUR=0` to confirm the
   solid fallback looks stable. Report whether you saw grey, white, transparent
   without blur, or black repaint boxes.

## Liquid ink (default)

The selected visual direction is a fixed dot matrix on an **opaque black face**.
Irregular pools of white light curl, stretch, merge and separate inside it.
Defaults: 140 px face, 28 cells across, square cells, Graphite (white), 1× speed.
The overlay starts with matching 196 px bounds and an 80 px bottom margin, placing
the smaller face higher above the taskbar than the earlier 180 px / 16 px setup.
The matrix is one native vector drawing surface, without a WebView or text glyphs.

- Entering: cells surface in a staggered spiral while the black pool spreads
  underneath, so the orb condenses instead of fading in.
- Leaving: the core evaporates first, the rim lifts and disperses, then the
  overlay window hides.
- Resting: slow organic drift at 12 fps, tinted by the chosen palette (Graphite by default).
- Listening: the same palette/Graphite color, with sustained inward radial waves and voice-level deformation of the whole fluid.
- Thinking: vivid cyan accent with a slow inward breath and centre shimmer; the fluid does not rotate as a whole.
- Speaking: vivid mint accent with sustained outward radial waves driven by playback level.
- Attention: vivid coral, slower heartbeat/pulse.

Listening/resting share a hue by design. Thinking, speaking and attention
crossfade through the same weights as the motion; the ripple is a coordinate
warp of the fluid field, not an added bright overlay.

Active states render at 30 fps and the 0.6-second entrance/0.5-second exit step
at 60 fps. Flow time is integrated independently of the state speed, and state
weights crossfade, so changing state does not jump the liquid to an unrelated
point. Hidden or paused views stop advancing the flow. Re-activating mid-exit
reverses from the current presence instead of replaying from empty.
The same spatial field is used across phases. State transitions change its
velocity and luminance rather than blending in an angle based on total uptime.
Assistant voice levels come from microphone/playback RMS; Settings supports simulation or manual levels for previewing.

The orb is **Liquid ink only** now; the earlier ASCII character modes are no
longer offered. Liquid ink offers 20 / 28 / 36 cells and square / round cells.
Orb diameter runs from **80–280 px**; size, speed, palette and voice controls
update both the preview and desktop orb. The black face stays opaque in either
UI theme.

Settings persist to `%LOCALAPPDATA%/Jen/native/settings.json` (`JEN_SETTINGS_PATH` overrides it): speech mode, voice output, wake enable/sensitivity and threshold values, end-of-speech silence, follow-up enable/wait, sounds, animation and every settings control. `--no-wake` and `--still` are session overrides. Power remains an `JEN_ALLOW_POWER` flag until a persisted sensitive-command setting exists. No new memory or CPU measurements are claimed.

Validation includes release tests for liquid bounds/visibility, voice
response, state speeds and hidden-view clock suspension. Clippy passes.

One text block with quantized per-character opacity forms the sphere, instead
of one widget per cell. Idle motion is capped at 12 fps and active states at
30 fps. Hidden views stop scheduling motion. These caps differ from the web
demo's animation-frame loop.

The backing blocks wallpaper inside the character field and fades to transparent
at its outer edge. Characters have a stronger opacity curve for desktop contrast;
character selection and motion are unchanged. This replaces the earlier uniformly
translucent glass disc, which washed out over bright, detailed wallpapers.

**Windows glass:** the dashboard uses DWM transient acrylic through the
creation-time no-redirection-bitmap / DirectComposition route. `JEN_WINDOW_BLUR=0`
forces the opaque fallback. Whole-frame presents are enabled for this window.
Rune is vendored at the pinned revision in [`vendor/rune`](vendor/rune/README.md)
for those two window options; the root manifest still repeats Rune's vendor
patches because Cargo does not inherit dependency patches. The existing Tauri
application is unchanged.

## Verify

```powershell
cargo fmt --manifest-path native/Cargo.toml --check
cargo clippy --manifest-path native/Cargo.toml --all-targets --all-features --locked -- -D warnings
cargo test --release --features tooling --manifest-path native/Cargo.toml --locked
cargo run --release --features tooling --manifest-path native/Cargo.toml -- --snap native/target/preview.png
cargo run --release --features tooling --manifest-path native/Cargo.toml -- --scene bright-background --snap native/target/contrast-bright.png
```

For repeatable memory measurements, quit other Jen previews and run these
separately with the same release executable:

```powershell
powershell -File native/measure-idle.ps1 -Seconds 30 -Mode TrayOnly
powershell -File native/measure-idle.ps1 -Seconds 30 -Mode Still
powershell -File native/measure-idle.ps1 -Seconds 30 -Mode Orb
```

`TrayOnly` starts without opening a rendered surface. `Still` shows the orb
without animation. `Orb` shows its idle animation. The script owns and stops
only the process it starts. `--tray-only` and `--still` can also be passed
directly to the executable. The preview window releases its renderer on close;
the overlay releases its surface on hide. Rune may retain a shared GPU device
temporarily, so hiding a previously shown orb is different from a fresh
tray-only launch.

On Windows this is still a GPU-rendered UI: removing WebView does not remove
the wgpu/Direct3D device, driver mappings, renderer buffers or font/text caches.
Being idle saves CPU, but those resources remain resident while an orb is shown.
Working set includes shared resident pages; private memory measures a different
quantity, so they should be reported separately rather than added together.
The display itself can use GPU memory outside these process figures.

Historical comparison before the smoked-glass/controls update (2026-11-15, Windows, release
with `tooling`, reduced Rune feature set, settings never opened): each mode
ran in a separate fresh process, with 5 seconds to settle and 30 seconds
sampled. No compilation ran during these samples.
These numbers do not measure the current renderer's larger grid, richer text
or blur and must not be presented as its current memory/CPU cost.

| Mode | Mean working set | Mean private memory | CPU, one-core equivalent |
| --- | ---: | ---: | ---: |
| Tray only | 15.75 MiB | 3.54 MiB | 0.000% |
| Still orb | 109.45 MiB | 85.50 MiB | 0.000% |
| Animated idle orb, 8 fps | 119.16 MiB | 97.41 MiB | 1.288% |

This isolates the large cost of opening the graphics/text rendering path;
it does not attribute every allocation to a particular subsystem. These are
short smoke measurements, not a long-duration leak test, a Tauri comparison,
or the full assistant's memory. GPU memory and speech/AI are excluded.

Run a release build for memory comparisons. Record the shell's working set/private bytes and CPU after 60 seconds with the preview closed and glyph resting, then repeat with the glyph hidden. Record GPU memory separately. Compare with the existing Tauri app under the same conditions. Later include all speech/model processes in total assistant memory. No memory reduction is claimed until measured.

Initial Windows release smoke measurement (2026-11-15): 30.28 seconds after a
5-second settling period, preview closed and glyph enabled: mean working set
107.19 MiB, mean private memory 82.64 MiB, CPU 0.000% of one core over that
interval. This sample excludes GPU memory, audio and inference, and was taken
while another build ran. It is not a controlled comparison against Tauri.

Validation on 2026-11-15: release builds with and without tooling succeeded;
headless snapshots were rendered on AMD Radeon integrated graphics with DX12
and visually inspected. A scripted click sequence selected the glyph states,
with the element tree confirming Thinking mid-sequence and Resting at the end.
For the smoked-glass update, 11 native tests cover character sets, grid bounds,
voice-level response, overlay control transfer, live UI selection and drag
cancellation. Classic, Dense, Binary and light-theme snapshots were inspected;
the scripted settings sequence selects the light theme, Mint and Speaking.
The latest build includes this update; the earlier memory numbers above do not.
Live tray menu interaction, click-through/focus and mixed-DPI behavior still
need desktop verification; headless checks do not establish those behaviors.

## Migration boundary

- Native Rust owns windows, tray, permissions, cancellation, and Windows tools.
- Keep the inference interface independent of Rune. Existing Python and llama.cpp runtimes can be reused while native replacements are validated.
- Retain deterministic command shortcuts. Evaluate a local decision model for semantic routing with an LLM fallback.
- Local processing is the default; internet-backed tools are allowed. Cloud processing requires explicit user selection.
- Conversation and everyday system actions are in scope for v1. Heavy autonomous workflows and account integrations are deferred. Screen understanding remains undecided.

Before replacing Tauri, verify native transparency, click-through and focus, mixed-DPI displays, tray close/reopen, sleep/resume, audio lifecycle and the combined process memory budget on Windows. Move the existing voice protocol behind an adapter rather than coupling it to UI state.
