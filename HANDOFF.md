# Jen — Agent Handoff

**Updated:** 2026-12-05  
**Repository:** `C:\\Users\\sehaj\\Documents\\jen`  
**Purpose:** Continue the Jen v1 rework from the native development branch in this working tree.

## Product direction

Jen is intended to be a small, always-available Windows voice assistant: answer questions, open apps and perform bounded system actions through short conversational turns. Keep ordinary decisions fast with deterministic shortcuts; use a local LLM when needed. It should feel responsive and polished while staying lightweight at rest.

The user explicitly wants local processing as the default, with internet available for tools and an explicitly selected online speech mode. This is not a strict offline-only product. Account integrations, screen understanding, and heavy autonomous workflows are outside this first release. Favor permission-aware, user-visible system actions.

The user chose a native Rune UI because a persistent WebView was considered too costly, while pure Rust UI work would be difficult. The existing Tauri beta is retained as a separate fallback/reference; do not silently replace it or reshape its behavior as part of native work.

## Architecture and stack

- **Desktop UI:** Rust + Anomaly's Rune native UI (pinned git revision in `native/Cargo.toml`), Windows tray, hidden main dashboard by default, floating click-through orb overlay.
- **Assistant core:** Python NDJSON subprocess, reusing the existing sidecar's local model and Windows tools through `native/backend/flow.py` and `runtime.py`. Rust owns child lifetimes and Windows kill-on-close jobs.
- **LLM:** local llama.cpp `llama-server`, preloaded in the background at app startup and released after 120 seconds without a request after the first real turn. The installed Vulkan runtime is preferred and the model is fully GPU-offloaded; CPU is the fallback and `JEN_GPU_LAYERS=0` forces CPU. Startup primes the action prompt/tool-schema KV cache. Deterministic shortcuts handle simple requests without inference. Current native flow deliberately permits at most one bounded tool action.
- **Local speech:** faster-whisper small.en, CPU int8; Kokoro ONNX `af_heart` local voice. Whisper loads after capture so microphone activation is immediate. A persistent Kokoro worker prewarms during requests, reuses the model, speaks sentence by sentence and expires after 120 seconds idle.
- **Optional online speech:** Google `en-IN` recognition and Edge `en-US-JennyNeural` voice, only when user selects Online speech. Audio goes to Google; reply text goes to Microsoft. It does not change local LLM/memory behavior.
- **Wake word:** existing trained `src-tauri/hey_jen.onnx` head through openWakeWord plus shared ONNX features. Wake audio remains in memory; only a triggered utterance is transcribed.
- **Orb:** original native fixed dot-matrix liquid ink. No WebView, copied third-party orb component or screen capture. Listening and speaking receive real audio RMS and apply directional radial pulses over the fluid.

## What is implemented

- Native Rune shell, tray lifecycle, orb animation and settings.
- Native release staging: PyInstaller onedir backend, Inno Setup installer, and first-run asset setup for the Qwen model, Whisper, Kokoro, wake features and Vulkan/CPU llama runtimes. Downloads are SHA-256 checked, resumable and shown on a setup screen; matching Tauri files are reused. Builds remain unsigned.
- Glass panel UI: 760 × 600 default / 700 × 520 minimum window with a 64 pt custom titlebar and Rune-drawn Windows caption buttons. Chat is conversation-first and has **no orb**: a centered editorial hero that types through `hey.` → `open something.` → `find something.` → `play something.` → `type something.` → `or just ask.` with a thin accent cursor and prompts when empty, then a transcript; motion off settles on `hey.`. One pill composer holds the dot-matrix talk glyph, field and arrow send, with clear **Wake word / Spoken replies / Speech** chips underneath. Settings is two-pane: a 140 px liquid-orb preview and phase list on the left, scrollable Window / Orb / Voice / Wake / Shortcuts / Preview sections on the right, including global activation-shortcut presets and the persisted **open chat on launch** option (off by default, so Jen starts in the tray). Page content unfolds from the top-right Settings control. The panel is flat smoked glass with a static dot-lattice field, the Jen logo and a light-theme variant; there are no decorative rings around the orb, and the dark theme has no coloured gradient. DWM removes the pale border and rounds the outer window. The dashboard is now created with `WindowOptions::no_redirection_bitmap` (a patch in `native/vendor/rune`) so DirectComposition owns its pixels from the first frame; DWM transient acrylic and an extended frame sit behind the translucent panel. It also sets `WindowOptions::whole_frames`: partial `Present1` damage rectangles blacked out the unpresented area around controls during scroll and page changes, so this window always presents the complete retained frame. `JEN_WINDOW_BLUR=0` forces the opaque fallback. The previous post-creation style swap flashed acrylic, reverted to grey and caused black repaint boxes, so it is gone. Live verification of the creation-time path is pending.
- Orb entry/exit motion: the liquid-ink matrix condenses from a staggered particle cloud with a growing black pool, and evaporates core-first with a lifting rim before the overlay hides. Re-entry mid-exit reverses from the current presence. Transitions step at 60 fps and are deterministic from orb presence, so snapshots stay stable. Liquid ink is now the only orb identity; saved ASCII settings normalize back to it.
- Text chat and bounded local tool flow; local model lifecycle, memory and subprocess protocol.
- Native capability registry and router (`native/backend/capabilities.py`, `flow.py`): deterministic shortcuts, direct stable-knowledge answers with no lookup tool, Jen-owned live weather/web lookup, and up to three ordered model tool calls for actions. Argument validation, risk levels, focus handoff and an opt-in sensitive power gate are in place. Command list: `native/CAPABILITIES.md`.
- Live lookup no longer depends on DuckDuckGo HTML, which currently serves a bot challenge. Weather uses Open-Meteo (including named cities), and web lookup uses Google News RSS plus Wikipedia summaries before an optional DuckDuckGo fallback.
- Stable knowledge such as "what is the meaning of a dicot" is answered directly even when earlier failed/truncated turns are in session history. Failed/refusal turns are filtered from replay.
- The assistant process starts with the app (normal/dashboard launches, not tray-only/orb-preview/headless) and asks the backend to preload the local model in a background thread. Weather and deterministic shortcuts still avoid the model; the backend session keeps the UI sink for later requests.
- Speed path: Vulkan runtime auto-detect with CPU fallback, full GPU offload, action-prompt KV-cache warmup, local Kokoro prewarm at startup (`keep_warm` until the first reply), and a persistent local Whisper worker prewarmed at startup. Measured backend warmup on this machine: GPU model load ~10 s, then the first real answer ~1.5 s.
- Music: named-song `play_music` resolves the first YouTube result and opens its watch URL with autoplay in the default browser. `resume music` and `continue music` are media resume; bare `play music` toggles media. Spotify/Apple Music are not integrated yet.
- Live command pass on 2026-11-22: app launch, window focus/minimize/maximize/close, clipboard copy/paste, keyboard select-all/undo/redo/save, dictation + Enter (two-line file verified), key presses, screenshot (file created and removed), brightness (90→100→90 restored), volume/media key dispatch, local time, memory and the blocked power path. Browser opening for `play_music` was not automated; YouTube ID resolution was verified for two songs.
- Settings persist to `%LOCALAPPDATA%/Jen/native/settings.json` (`JEN_SETTINGS_PATH` overrides): speech mode, speak replies, wake enable/sensitivity, sounds, animation and all appearance fields. `--no-wake` and `--still` are session overrides; power still uses `JEN_ALLOW_POWER`.
- Orb states now have distinct motion and accents: resting/listening use the chosen palette (Graphite by default) with inward waves, thinking is vivid cyan with a slow inward breath and centre shimmer (no whole-field rotation), speaking vivid mint with outward waves, attention vivid coral. Listening/resting intentionally share a hue. Waves advect the entire fluid sample field rather than adding a separate bright ripple layer. Accents crossfade with state weights.
- Wake transcripts strip "Hey Jen" and near-miss prefixes such as "agent"/"pigeon"; one-word commands strip trailing punctuation before deterministic route matching.
- Hey Jen now runs as a persistent worker with pause/resume control. Rust pauses it during requests/TTS and resumes it immediately after the turn instead of killing/reloading openWakeWord. The worker preloads its Whisper model too. Appearance exposes wake peak/support thresholds, support-frame count and sensitivity presets; values persist and are sent on resume.
- End-of-speech silence is a persisted Appearance slider (default 2.8 s, 1–5 s). Capture uses it for Talk, wake commands and follow-ups.
- Follow-up listening: after a successful voice turn, Jen can listen for 4–15 seconds without the wake word, chaining at most two follow-ups. A timeout emits a quiet `followup_empty` and rearms wake. The UI holds the listening state across the idle event so there is no flash between TTS ending and the mic reopening, and weather follow-ups such as “and in Delhi?” reuse the previous lookup context.
- Multi-step tool turns: up to three tools execute in order, with stop-on-failure and one combined reply. Type+Enter, resume/volume and open+search also have deterministic two-step fast routes; few-shot examples cover the model-driven cases.
- Local/online speech choices, local Whisper and Kokoro, measured voice levels, cached voice worker and rapid Listening transition.
- Capture endpointing now waits the persisted End silence (default 2.8 s, range 1–5 s) and applies the same bounded PCM gain to online recognition as local Whisper. This targets the reported sentence-tail truncation ("what is the meaning of a … dicot") and needs live microphone confirmation.
- Background Hey Jen listener, short command pre-roll and wake score/RMS diagnostics.
- Voice activation via Talk and a global shortcut (Ctrl+Shift+R by default, configurable in Settings); activation, success and error cues are PCM copies of the prior beta audio assets.
- Orb is intended to stay hidden at rest, appear during voice interaction and dismiss shortly after completion. Normal launches run from the tray by default; **Window → open chat on launch** controls whether the dashboard opens, `--dashboard` forces it, and `pnpm dev:native -- --dashboard` does the same for iteration.
- Settings controls include density, cell shape, palette/theme, orb size (80–280 px), motion/glow/level simulation, wake sensitivity and global activation-shortcut presets (Ctrl+Shift+R, Ctrl+Alt+J, Ctrl+Shift+Space).
- Local Python environment/model setup scripts and an incremental native dev supervisor.

## Current unresolved issues / caveats

### Hey Jen human detection: live activation now works, earlier diagnostic unexplained

The user reported on 2026-11-21 that wake activation works in their live session. An earlier 20-second diagnostic had failed: the status showed “Hey Jen is listening locally” without activation, with a peak custom-model score of **0.0016** and max raw RMS **379**, while a synthesized sample scored **0.844**. The discrepancy remains unexplained; do not lower thresholds to near zero. If it regresses, run the no-audio-save comparison only with consent, inspect the selected Realtek/WASAPI endpoint, and compare wake scores with local transcription.

The live issue after activation was the wake phrase leaking into the command transcript as “agent”, “pigeon” or “Hey John”. `wake_word.strip_wake` now removes those prefixes before the assistant sees the request, and one-word commands are punctuation-normalized before deterministic routing. Confirm “Hey Jen, pause” and “Hey Jen, pause music” in a live run.

The “missed after an action” gap was addressed structurally: the wake worker is no longer killed and reloaded after every turn. Rust pauses it during the turn, then sends `resume` with the current thresholds. Appearance now exposes peak/support thresholds and support-frame count as persisted settings; sensitivity presets populate them. Live verification of the persistent pause/resume path and the new defaults is still required.

### Speech-tail truncation was reproduced from the UI, fix needs live confirmation

The 2026-11-19 report showed Talk/wake transcripts ending before the final noun: "what is the meaning of a" for "what is the meaning of a dicot" (twice, with Online speech selected). The recorder was ending the phrase after 0.9 seconds of quiet, and online recognition received the unmodified low-level microphone signal. Endpointing is now 1.8 seconds, the manual capture threshold is capped below quiet speech peaks, and both engines receive bounded gain. Confirm with a live recording that a deliberate 1–1.5 second pause before the last word is retained; do not lower thresholds to compensate.

### Voice barge-in is planned, not implemented

Ctrl+Shift+R can interrupt the current turn, but a wake phrase spoken during TTS does not yet preempt it. A correct implementation should keep the wake worker armed during speaking (opt-in), send a cancel signal that stops the TTS worker without killing the main backend/model, queue the wake transcript, and start the queued turn after the old request acknowledges cancellation. The current `Bridge::stop_main` kills the Python session, so using it for barge-in would force a GPU model reload; that is unacceptable. Follow-up and compound actions are implemented; barge-in remains the next conversational feature.

### Expanded capabilities were partly live-verified

The 2026-11-22 live pass covered app launch, window focus/minimize/maximize/close, clipboard, keyboard shortcuts, dictation, key presses, screenshot, brightness with restore, volume/media key dispatch, time, memory and the blocked power path. Remaining gaps: browser opening for `play_music` (ID resolution was verified, not the tab/autoplay), exact focus handoff when Talk was clicked rather than wake/hotkey, and multiple same-titled windows. Window control uses best-title matching; a generic “notepad” can target a different Notepad window than intended. A first test pass hit the existing PowerShell profile Notepad; its disk file was unchanged, but the window was closed and reopened. Exact window selection (HWND/tab) is a follow-up.

YouTube autoplay follows the default browser's media-autoplay policy; the correct video opens even if the browser starts it paused. Power commands remain hidden unless `JEN_ALLOW_POWER=1`; a persisted settings toggle is still missing.

Generic `web_search` is now a news-plus-reference lookup, not a full web index. It returns Google News RSS headlines and Wikipedia summaries, and may honestly report that the snippets do not answer a very specific live question. A keyed search provider (Brave/Tavily or similar) is the next reliability step if broad live answers are required.

### Orb visibility and wake startup must be exercised live

The new request-flow code and hidden-overlay default compiled, but tray/hotkey/wake interactions have not been verified in the actual Windows UI after these changes. In particular, confirm that the UI initialiser's `arm_wake()` runs once the Rune event loop can service events; if it does not, defer arming until startup/update. Confirm error status remains visible in dashboard when the hotkey is unavailable.

### Handoff gaps to review

Some native docs are likely stale/inconsistent in details. Review the following against current code before treating as final: wake enabled by default on a fresh profile vs persisted preference; the bridge's prepare-only TTS warmup and focus-handoff UI event both use ID 0 while Rust event filtering treats ID 0 specially; appearance control sizes; helper scripts and benchmark args. Settings now persist through `native/src/settings.rs`; confirm the file is created on the first change and that `--no-wake`/`--still` do not overwrite the saved preference. The wake switch defaults to enabled on a fresh profile and then follows the saved value. The tool surface is documented in `native/CAPABILITIES.md`; keep it in sync with `capabilities.py`.

Native packaging exists (`native/build_release.py`), but the installer and first-run download flow still need a clean-VM test. Builds are unsigned. The system-action scope is intentionally narrower than the legacy beta README claims.

## Release readiness for the native rework

### P0 — must ship

1. **Installer and first run.** A one-folder backend and Inno Setup installer are staged; the app auto-downloads missing Qwen, Whisper, Kokoro, wake and llama runtime assets with checksums and resume. Still needed: clean-VM install/first-run/update/uninstall test, disk-space preflight, a retry button for failed setup, a single-instance mutex, and code signing (deferred to SignPath).
2. **Live voice acceptance.** Run wake → command → reply → immediate re-wake 20+ times on the target microphone. Confirm default 2.8 s endpointing, follow-up timeout, Stop/cancel, TTS rearm, empty-transcript recovery and hotkey conflict handling. This is still the largest untested surface.
3. **Panel verification.** Check DWM-rounded corners (no white border), custom caption buttons at 100/125/150% DPI, multi-monitor, resize to 700 × 520, light/dark themes, Windows 10 fallback, keyboard focus order and screen-reader labels. Verify the page transition, scrolling/page changes are free of black repaint boxes, and the creation-time acrylic path shows a stable blurred backdrop. Confirm the titlebar stays translucent with no gray non-client band, DWM's rounded frame is intact, and only Rune's drawn window controls appear (the native caption style is removed, not DWM non-client rendering). Confirm the window title is **Jen**, the taskbar/Alt+Tab/tray icons use the Jen logo, closing the dashboard hides it instead of exiting, and reopening from the tray restores it. Toggle **Window → open chat on launch** on and confirm the next launch opens the dashboard; leave it off and confirm a normal launch stays in the tray.
4. **Exact window targeting.** Capture the foreground/recent HWND for type, key and window commands. Title matching can currently target the wrong Notepad/Chrome window when two are open.
5. **Barge-in decision.** Either ship cancellable playback/backend cancellation that preserves the loaded model, or explicitly document barge-in as unavailable. The current `stop_main` path forces a model reload and is not suitable.
6. **Settings and lifecycle.** Add opt-in Windows auto-start (the in-app **open chat on launch** and close-to-tray options exist), microphone selection, model/engine selection, a reset-to-defaults action and persisted sensitive-command protection. Surface tray balloon errors for hotkey/wake failures because normal launches are windowless.

### P1 — release quality

7. **Fast English STT experiment.** Prototype Parakeet Unified EN 0.6B behind a setting; keep faster-whisper as the default until real-microphone accuracy and latency are measured. See the evaluation below.
8. **Search provider.** The keyless Google News + Wikipedia path is honest but limited for narrow live questions. Add a keyed provider or clearly label the limitation.
9. **Diagnostics.** Version/build info, log export, microphone/model health checks, offline-mode explanation and a safe reset path.
10. **Performance budget.** Record cold start, idle RAM/GPU, first-answer latency, dashboard blur cost, and memory after a long dictation. Keep release-GPU-when-hidden behavior.
11. **Privacy surface.** Make online-speech and live-lookup data flow visible where the mode is chosen, not only in the footer.
12. **Docs.** Refresh the root README so Tauri-beta claims are not presented as native scope; keep `native/CAPABILITIES.md` in sync with `capabilities.py`.

### P2 — after this release

- Verify the creation-time no-redirection-bitmap / DWM acrylic dashboard window. If it still fails, plan a separate native backdrop surface; do not return to the post-creation style swap.
- Streaming partial transcripts and Parakeet TDT v3 for 25 European languages.
- Spotify/Apple Music, auto-update channel, richer window/tab targeting.

### Speech-engine evaluation: Parakeet Unified EN 0.6B

- Current faster-whisper small.en CPU int8 baseline on this PC: a 6.0 s TTS clip took **2.0 s**; a 20.4 s clip took **2.8 s** after warmup. Most of the short-utterance delay is fixed encoder cost, which is exactly what makes conversation feel slow.
- Parakeet Unified EN 0.6B is English-only, cased/punctuated, ~633 MB int8 ONNX and ~1 GB peak RAM. The ONNX export is offline/non-streaming, which fits the existing record-then-transcribe pipeline. `sherpa-onnx` 2.0.3 exposes `OfflineRecognizer.from_nemo_transducer` and has Windows/Python 3.13 wheels; no NeMo or torch is required.
- License: NVIDIA Open Model License (commercial/non-commercial use allowed); the HF metadata has also carried CC-BY-4.0. Published CPU numbers are ~20–25× real time on a Ryzen 7 7800X3D (5.2 s in 0.21 s), so a 3–6× gain over the current Whisper path is plausible on this machine.
- Recommendation: add it as an opt-in **Fast English** engine with lazy load and automatic fallback to Whisper, then benchmark 10–20 real microphone clips (commands, names, quiet speech) before considering it the default. Do not make it a release blocker for the panel rework.

## Latency plan (after the glass panel pass)

Current sequential cost after the user stops speaking: ~2.8 s endpoint silence + ~2.0 s final Whisper on a 6 s clip + ~1.5 s local answer + TTS start. Streaming ASR alone does not remove most of that; overlap and endpointing do.

1. **Adaptive endpointing first.** Replace the fixed SpeechRecognition pause with VAD plus transcript-stability scoring. Target 500–700 ms after a complete phrase, with a longer fallback when the partial text is still changing. Add push-to-talk (release ends immediately) and reuse one microphone stream for wake + capture instead of reopening and recalibrating per turn. Expected saving: ~2 s, before any new ASR model.
2. **Stream the reply and voice.** `src-tauri/sidecar/client.py` currently sends `"stream": False`; `native/backend/main.py` waits for the whole reply and then calls `speech.speak(reply)`. Emit token/sentence deltas, show partial text in the panel, and feed Kokoro the first completed sentence while the rest generates. This cuts time-to-first-audio, not total generation.
3. **Pick the final ASR engine.** Benchmark Parakeet Unified EN offline and a streaming Zipformer on 10–20 real microphone clips. A fast offline final after a short endpoint can match a streaming model end-to-end while giving better accuracy; add partials only when the streaming model proves reliable.
4. **Speculative prep, not speculation on destructive actions.** Use stable partial text to prefill the LLM prefix or pre-open safe targets; never type/send/delete/power on an unstable transcript. Keep the model resident for the active session instead of paying the 120 s idle reload after a pause.
5. **Instrument the handoff.** Timestamp speech-end, final transcript, route decision, first token, first audio and completion, and surface them in dev builds. Optimize the measured stage rather than guessing.

## What remains

1. Verify the new persistent wake pause/resume path and threshold controls live. Human Hey Jen capture worked before this refactor; the earlier 0.0016 diagnostic remains unexplained. If it regresses, resume with user consent for the no-audio-save comparison and inspect endpoint/sample-rate conversion.
2. Run the real app in `pnpm dev:native`. Verify startup model preload, first Talk response, persistent wake rearm immediately after an action, end-silence behavior, follow-up listening/timeout, multi-step commands, local Kokoro playback, online mode, stop/cancel, hotkey conflict, tray and persistence after restart. Close the dashboard and confirm wake/hotkey still work, then reopen it from the tray; toggle **Window → open chat on launch** and confirm the next launch follows it.
3. Verify that the orb condenses only on Talk/hotkey/wake activation, responds to real listening/speaking levels, and evaporates fully before hiding. Confirm a re-activation during the exit does not flash or double-hide, and that the dashboard stays compact and is available via tray.
4. Validate auto-start wake behavior and rearming after error, empty transcript, cancel and TTS. Avoid self-wake during Jen's speech.
5. Finish the live command pass: browser opening/autoplay for `play_music`, focus handoff through the actual overlay when Talk was clicked, and multiple same-titled windows. Most other commands were exercised on 2026-11-22.
6. Fix any inaccurate native README/root README claims about scope and current behavior. Keep `HANDOFF.md` and `native/CAPABILITIES.md` current.
7. Package and release the native app with the staged installer and first-run asset setup; the Tauri release workflow is still the active publisher until that pipeline is switched over.

## Suggested next changes (reviewed, not yet implemented)

1. Make the backend/TTS cancellable for voice barge-in. Add a control channel that stops the TTS worker without killing the model session, keep the persistent wake worker armed during TTS (opt-in), queue the barge transcript, and start it after the old request acknowledges cancellation. Do not use `stop_main` for this; it forces a model reload.
2. Add exact window selection (HWND or picker) to `window_control`. Title matching is ambiguous when two Notepad/Chrome windows are open; the first live pass targeted an existing profile Notepad on a generic “notepad” request.
3. Decide whether the prewarmed model should stay resident for the whole app lifetime. It currently preloads at startup but returns to the 120-second idle release after the first real turn; removing that release trades memory for always-warm first responses.
4. Surface hotkey registration failures outside the dashboard. Normal launches are windowless, so the current status text is invisible; use a tray balloon or tooltip.
5. Replace the `event.id != 0` wildcard filter with explicit event channels. The prepare-only TTS request and the focus-handoff UI event both use ID 0, so this is fragile rather than broken.
6. Add a keyed search provider (Brave/Tavily or similar) for broad live lookups. The keyless native fallback uses Google News RSS and Wikipedia because DuckDuckGo HTML currently serves a bot challenge; it is honest but limited for narrow live questions.
7. Package or freeze the Python backend and speech/wake models before any beta release; the current build still needs a working Python install and downloaded assets.
8. Rewrite the root README so beta features (cloud LLMs, auto-start, follow-up/barge-in, screen reading, accounts) are not presented as current native v1 scope; the native command list is now in `native/CAPABILITIES.md`.
9. Replace `audioop.rms` with a small NumPy RMS helper; `audioop` is deprecated and slated for removal from Python.
10. Move `JEN_ALLOW_POWER` into persisted, user-visible sensitive-command protection before calling the capability complete.
11. Add Spotify/Apple Music integrations and a choose-service setting after the YouTube named-song flow. YouTube is the default browser path today; browser autoplay policy can leave the right video open but paused.
12. Add a “play music” default (station/playlist/service) if bare “play music” should start content rather than toggle/resume current media.

## Run and verify

From repository root in PowerShell:

```powershell
pnpm dev:native
```

This builds the debug native app and opens the dashboard, rebuilding/restarting on source edits. Normal build launch starts in tray with the persisted wake preference (enabled by default) and orb hidden; the local model preloads in the background. Use `--dashboard` to show the dashboard, `--no-wake` to disable wake, and `--orb-preview --no-wake` for an idle orb preview. Setup for a fresh checkout is documented in `native/README.md`; it creates `native/.venv`, and missing speech/model/runtime assets are fetched automatically on first launch.

Recent verification in this working tree: **174 Python tests passed; 42 Rust tests passed; Clippy passed.** Stable-knowledge routing, named-city weather, the news/reference lookup, GPU model preload, KV warmup, TTS/Whisper worker startup and YouTube ID resolution were exercised. A partial live command pass covered the desktop actions listed above. Settings round-trip/corrupt-file tests, distinct state-accent tests, wake-prefix/one-word tests, multi-step ordering/cap tests and follow-up timeout/transcript protocol tests were added. Headless snapshots were rendered for Listening, Thinking, Speaking and Attention accents, plus the `condensing` and `evaporating` scenes. `python native/dev.py --check` built successfully. Browser autoplay, full focus handoff through the real overlay, and overlay show/hide timing still need live checks.

## Working-tree cautions

The repo has uncommitted work from several related tasks. Do not reset, clean, checkout over, or commit/push without explicit user direction. Relevant current modified/untracked paths include `native/`, `tests/test_native_backend.py`, root `README.md`, `package.json`, `.gitignore`, `src-tauri/sidecar/client.py`, `HANDOFF.md` and `jen-v2.md`. `jen-v2.md` is an older session export and not authoritative product scope. The Tauri files remain the beta reference; native development is an additive migration.
