//! Native Jen shell with a lazy local assistant process and a liquid matrix overlay.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bridge;
mod glass;
mod glyph;
mod hotkey;
mod ink;
mod orb;
mod settings;
mod sounds;
mod ui;

use glyph::{GlyphState, Orb};
use rune::{Align, App, AppSpec, OverlaySpec, ScreenEdge, Titlebar, WindowOptions};
use std::error::Error;
use std::sync::Arc;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use ui::State;

fn main() -> Result<(), Box<dyn Error>> {
    let headless = std::env::args().any(|arg| {
        matches!(
            arg.as_str(),
            "--snap" | "--tree" | "--trace" | "--frames" | "--strip" | "--list-scenes"
        )
    });
    let settings = if headless {
        settings::Settings::default()
    } else {
        settings::load()
    };
    let tray_only = std::env::args().any(|arg| arg == "--tray-only");
    let forced_dashboard = std::env::args().any(|arg| arg == "--dashboard");
    let windowless = !headless && !forced_dashboard && (tray_only || settings.start_in_tray);
    if !headless {
        rune::set_app_icon(include_bytes!("../../public/logo.png").to_vec())?;
    }
    let bridge = Arc::new(bridge::Bridge::default());
    let mut app = App::new(AppSpec {
        scenes: &[
            ("assistant", |s: &mut State| s.appearance_page = false),
            ("assistant-light", |s: &mut State| {
                s.appearance_page = false;
                s.orb.appearance.dark = false;
            }),
            ("setup", |s: &mut State| {
                s.appearance_page = false;
                s.setup = Some(ui::SetupStatus {
                    text: "Downloading Qwen 3.5 4B…".into(),
                    percent: 42.0,
                    failed: false,
                });
            }),
            ("conversation", |s: &mut State| {
                s.appearance_page = false;
                s.orb.animate = false;
                s.orb.phase = GlyphState::Idle;
                s.detail.clear();
                s.messages = vec![
                    (
                        "You".into(),
                        "open notepad and type down the three things I need tomorrow".into(),
                    ),
                    (
                        "Jen".into(),
                        "Notepad is open with a short list: the water bill, the 9:30 call, and the package at the front desk.".into(),
                    ),
                    ("You".into(), "perfect, thank you".into()),
                    (
                        "Jen".into(),
                        "Anytime. Say “Hey Jen” if you want me to add anything else.".into(),
                    ),
                ];
            }),
            ("listening", |s: &mut State| {
                s.orb.phase = GlyphState::Listening;
                s.orb.animate = false;
            }),
            ("listening-chat", |s: &mut State| {
                s.appearance_page = false;
                s.orb.phase = GlyphState::Listening;
                s.orb.animate = false;
                s.detail = "Listening…".into();
            }),
            ("busy-chat", |s: &mut State| {
                s.appearance_page = false;
                s.orb.phase = GlyphState::Thinking;
                s.orb.animate = false;
                s.active_request = Some(1);
                s.detail = "Thinking locally…".into();
                s.messages = vec![(
                    "You".into(),
                    "what's the weather in Tokyo?".into(),
                )];
            }),
            ("thinking", |s: &mut State| {
                s.orb.phase = GlyphState::Thinking;
                s.orb.animate = false;
            }),
            ("speaking", |s: &mut State| {
                s.orb.phase = GlyphState::Speaking;
                s.orb.animate = false;
            }),
            ("error", |s: &mut State| {
                s.orb.phase = GlyphState::Error;
                s.orb.animate = false;
            }),
            ("dense", |s: &mut State| {
                s.orb.appearance.style = orb::VisualStyle::Ascii;
                s.orb.appearance.charset = orb::Charset::Dense
            }),
            ("binary", |s: &mut State| {
                s.orb.appearance.style = orb::VisualStyle::Ascii;
                s.orb.appearance.charset = orb::Charset::Binary
            }),
            ("light", |s: &mut State| s.orb.appearance.dark = false),
            ("bright-background", |s: &mut State| {
                s.bright_backdrop = true
            }),
            ("condensing", |s: &mut State| {
                s.orb.presence = 0.42;
                s.orb.presence_target = 1.0;
            }),
            ("evaporating", |s: &mut State| {
                s.orb.presence = 0.45;
                s.orb.presence_target = 0.0;
            }),
        ],
        poll: Some(ui::poll),
        min_size: Some((700.0, 520.0)),
        ..AppSpec::new("Jen", (760.0, 600.0), State::default, ui::view)
    })
    // Closing the dashboard hides it; Jen keeps running in the tray until Quit.
    .keep_running()
    .release_gpu_when_closed()
    .window_options(WindowOptions {
        transparent: glass::requested(),
        no_redirection_bitmap: glass::requested(),
        whole_frames: glass::requested(),
        ..WindowOptions::default()
    })
    .titlebar(Titlebar::new(64.0))
    .on_window(glass::apply)
    .on_visibility(|state, visible, _| state.orb.visible = visible);
    let orb_preview = std::env::args().any(|arg| arg == "--orb-preview");
    let wake_allowed = !headless && !tray_only && !std::env::args().any(|arg| arg == "--no-wake");
    let animate = settings.animate && !std::env::args().any(|arg| arg == "--still");
    let warm_model = !headless && !tray_only && !orb_preview;
    let overlay = app.overlay(
        OverlaySpec {
            name: "jen-glyph",
            size: (196.0, 196.0),
            edge: ScreenEdge::Bottom,
            margin: 80.0,
            align: Align::Center,
            inset: 0.0,
            interactive: false,
            view: glyph::overlay_view,
        }
        .options(rune::OverlayOptions::default())
        .release_gpu_when_hidden()
        .poll(glyph::poll),
        Orb {
            animate,
            visible: orb_preview,
            appearance: settings.appearance.normalized(),
            ..Orb::default()
        },
    );
    let state_overlay = overlay.clone();
    let state_bridge = bridge.clone();
    let state_handle = app.handle();
    let shortcut = settings.shortcut;
    let mut app = app.init(move || {
        let mut state = State {
            overlay: Some(state_overlay.clone()),
            orb: Orb {
                animate,
                visible: !windowless,
                appearance: settings.appearance.normalized(),
                ..Orb::default()
            },
            appearance_page: headless,
            bridge: (!headless).then(|| state_bridge.clone()),
            handle: (!headless).then(|| state_handle.clone()),
            voice_output: settings.voice_output,
            online_speech: settings.online_speech,
            shortcut,
            start_in_tray: settings.start_in_tray,
            audio_feedback: settings.audio_feedback && !headless && !tray_only,
            animate_preference: settings.animate,
            end_silence: settings.end_silence.clamp(1.0, 5.0),
            followup_enabled: settings.followup_enabled,
            followup_seconds: settings.followup_seconds.clamp(4.0, 15.0),
            wake_enabled: wake_allowed && settings.wake_enabled,
            wake_preference: settings.wake_enabled,
            wake_sensitivity: settings.wake_sensitivity.min(2),
            wake_peak: settings.wake_peak.clamp(0.2, 0.95),
            wake_frame: settings.wake_frame.clamp(0.1, 0.8),
            wake_frames: settings.wake_frames.clamp(1, 5),
            ..State::default()
        };
        if warm_model
            && let (Some(bridge), Some(handle)) = (state.bridge.clone(), state.handle.clone())
        {
            bridge.warm(
                Arc::new(move |event| {
                    handle.update(move |state, _| state.receive(event));
                }),
                settings.online_speech,
                settings.voice_output,
            );
        }
        state.arm_wake();
        state
    });
    if windowless {
        app = app.windowless();
    }
    let arguments: Vec<_> = std::env::args().collect();
    if let Some(path) = arguments
        .windows(2)
        .find(|pair| pair[0] == "--dev-control")
        .map(|pair| std::path::PathBuf::from(&pair[1]))
    {
        let handle = app.handle();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(200));
                if std::fs::read_to_string(&path).is_ok_and(|text| text.trim() == "stop") {
                    handle.quit();
                    break;
                }
            }
        });
    }
    // Snapshots must not leave a tray icon in the desktop session.
    let _tray = if headless {
        None
    } else {
        let menu = Menu::new();
        let open = MenuItem::new("Open dashboard", true, None);
        let show = MenuItem::new(format!("Talk to Jen · {}", shortcut.label()), true, None);
        let hide = MenuItem::new("Stop interaction", true, None);
        let quit = MenuItem::new("Quit Jen", true, None);
        menu.append_items(&[&open, &show, &hide, &quit])?;
        let open_id = open.id().clone();
        let show_id = show.id().clone();
        let hide_id = hide.id().clone();
        let quit_id = quit.id().clone();
        let handle = app.handle();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == open_id {
                handle.open();
            } else if event.id == show_id {
                handle.update(|state, _| state.activate_voice());
            } else if event.id == hide_id {
                handle.update(|state, _| state.cancel());
            } else if event.id == quit_id {
                handle.quit();
            }
        }));
        let click_handle = app.handle();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                click_handle.open();
            }
        }));
        let icon = Icon::from_rgba(glyph::tray_pixels(), 32, 32)?;
        let tray = TrayIconBuilder::new()
            .with_tooltip("Jen")
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .build()?;
        if orb_preview {
            overlay.show();
        }
        Some(tray)
    };
    let _hotkey = if headless || tray_only {
        None
    } else {
        let handle = app.handle();
        match hotkey::Hotkey::register(shortcut, move || {
            handle.update(|state, _| state.activate_voice())
        }) {
            Ok(key) => Some(key),
            Err(error) => {
                let message = format!(
                    "{} is unavailable ({error}). Pick another shortcut in Settings or use Talk.",
                    shortcut.label()
                );
                app.handle().update(move |state, _| state.detail = message);
                None
            }
        }
    };
    let result = app.try_run();
    bridge.stop();
    result?;
    Ok(())
}
