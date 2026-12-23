# haven-ui

Haven's local host derives from the Apache-2.0 GPUI 0.2.2 crate. It retains
the platform, shaders, text engine, element API, entity runtime and test
support. The application uses it by path. The crate remains outside the
workspace. `haven-patches.diff` is the historical patch set from before the
Hemlock port. Git history records subsequent changes.

## Hemlock integration

- `scene.rs` hands clipped commands to the Blood display list. It keeps one
  GPU payload per draw and uses the planned permutation for replay. The
  original bounds tree and batch merge are gone.
- `window.rs` passes pre-clipped targets to Hemlock for hover and scroll
  routing. `elements/uniform_list.rs` uses its half-open visible range.
- `taffy.rs` uses generation-aware node storage. The Mac backend creates
  path attachments and pipelines on demand, starts with smaller atlas
  pages and instance buffers, and caches scaled fonts.
- `Cargo.toml` pins Hemlock. The build needs Blood 0.0.19. See
  [the integration tests and benchmarks](../../docs/HEMLOCK.md) before
  changing the revision or adapting a newer host.

## 1. Font smoothing (sharper text, mainly on non-Retina displays)

`src/platform/mac/text_system.rs`, `src/text_system.rs`, `src/window.rs`

Stock gpui rasterizes glyphs into an alpha-only bitmap. CoreText never
applies font smoothing ("stem darkening") there, so gpui text comes out
thinner and softer than native AppKit text. The difference is most visible on
1x displays.

With the patch, glyphs are drawn white on black into an opaque RGB bitmap
with `CGContextSetShouldSmoothFonts(true)`. The brightest channel becomes the
coverage, and raster bounds grow by 1px per side to make room for the
dilation. Emoji are unchanged.

- `gpui::set_font_smoothing(bool)` and `gpui::font_smoothing()` toggle it at
  runtime. The flag is part of `RenderGlyphParams`, the glyph-atlas key, so
  toggling re-rasterizes glyphs instead of reusing stale ones.
- In Haven it's the Settings ▸ Appearance ▸ Font smoothing switch, and
  `HAVEN_FONT_SMOOTHING=0|1` overrides it for before/after captures.
- `scripts/text-render-compare.swift` compares stock, smoothed and AppKit
  rendering offscreen.

## 2. Synthetic drag stops when no button is held

`src/platform/mac/window.rs`, `handle_view_event` and `synthetic_drag`

While the mouse button is held, gpui replays the last drag event every 16ms
until a mouse-up. When Haven hands a file drag to AppKit (dragging files out
of the window, see `crates/haven/src/native_drag.rs`), the native drag session
swallows that mouse-up, and the replay would run forever. The loop now stops
on any mouse move with no button pressed, and on its next tick once
`NSEvent.pressedMouseButtons` is 0. The second check covers drops that
activate another app, where the cursor never comes back over Haven.

## 2b. External drags: source operations and an honest cursor badge

`src/interactive.rs`, `src/platform/mac/window.rs` (`drag_operation`)

Stock gpui answers every external file drag with "copy" and doesn't say what
the source allows. The patch records whether the drag source allows moving
(`draggingSourceOperationMask` & Move), readable through
`gpui::external_drag_allows_move()`. It also answers Move, with no badge,
when the source allows it and ⌥ isn't held, and Copy ("+") otherwise. Haven
copies from apps that only lend their files (an editor's file tree, a mail
attachment) and keeps Finder's rules for Finder drags.

## 3. Warning fix

`src/taffy.rs`: explicit `f32` literals (the `float_literal_f32_fallback`
future-incompatibility warning).

## Updating the host

Port upstream fixes selectively. Replacing this tree with a fresh crate
would drop Hemlock and the Mac-specific changes. Preserve both the license
and the original notices. Run the frame comparisons, the scene benchmark
and the font check in `.claude/skills/verify/references/font-rendering.md`.
