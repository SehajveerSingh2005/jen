# Vendored Rune

This is the pinned Rune revision from `native/Cargo.toml`'s original git
dependency (`1dba3423fd1f1904553422e7814700f817abe8af`), copied locally for one
Windows window change:

- `crates/rune/src/window/spec.rs`: `WindowOptions::no_redirection_bitmap`.
  When set, the window is created with winit's
  `with_no_redirection_bitmap(true)` so DirectComposition owns its pixels. The
  dashboard needs this at creation time; setting `WS_EX_NOREDIRECTIONBITMAP`
  after Rune has made its GPU surface flashes acrylic and then reverts.
- `WindowOptions::whole_frames`, passed into `window::damage::Damage`, so a
  translucent DirectComposition window presents the complete retained frame.
  Partial `Present1` damage rectangles turned the unpresented area black around
  controls during scroll and page changes.
- `crates/rune/src/platform/win32/frame.rs`: `framed` also accepts a
  `WS_THICKFRAME` window whose native `WS_CAPTION` style the app removed. The
  dashboard does this so DWM cannot composite a system caption under Rune's
  drawn buttons in the acrylic frame; the thick frame keeps resize edges, snap,
  the window menu and DWM's rounded corners.
- Crate-level lint allowances in `crates/rune/src/lib.rs` and
  `vendor/tiny-skia-path/src/lib.rs`: the pinned sources predate newer Rust
  lints, and their warnings otherwise bury warnings from `native/src` on every
  dev build. Only upstream warning categories are allowed; `native/src` keeps
  its normal lints.

When Rune is upgraded, re-copy the upstream crates and re-apply those fields.
The rest of the Rune source is untouched. The app root still owns the winit,
wgpu-hal, parley_engine and accesskit patches that Rune's workspace would
normally apply.
