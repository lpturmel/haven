# Haven design brief

Haven is a keyboard-first macOS file manager with a translucent sidebar and an opaque content card. This document tracks design goals. Some goals remain open. See [the build guide](../README.md) for current shortcuts, [Native Haven](HEMLOCK.md) for implementation details and benchmarks, and [the original brief](https://github.com/lpturmel/haven/blob/6d77a7f3cca5d2e2c3fa5c3d838d630aec260f73/docs/PLAN.md) for earlier architecture decisions.

## Ownership

- `app/` uses Blood for window lifetimes, view state, input, settings and commands. The same handlers serve onscreen events and offscreen tests.
- `plans/` computes responsive geometry. `files/` owns filesystem services, background jobs, persisted state and preview data. Neither depends on a window.
- [Hemlock](https://github.com/lpturmel/hemlock) owns the native window backend, text, image decoding, element routing and Metal presentation. `hemlock.rev` pins the source revision. No separately built UI host is required.

## Look and window

- Give the main window a transparent title bar, inset traffic lights and a 900×560 minimum size.
- Keep the native visual effect behind the translucent sidebar. Preserve legibility on a bright desktop.
- Inset the opaque `#1c1c1f` main card six points from the window edge. Use a ten-point corner radius and a fine light border.
- Keep text, muted text and faint labels at `#ececf1`, `#9a9aa5` and `#6b6b75`. Use blue selection, red danger states and the seven Finder tag colors.
- Use the system UI font at the display's backing scale. Retain smoothing as a preference.

## Browsing goals

- **Start page and sidebar** — Support pins, history, mounted drives, volume space, eject controls and Finder tag results. Stale pins must be removable even if the target is missing.
- **Path bar** — Use breadcrumbs with absolute paths. Let users edit with ⌘L, complete a prefix with Tab and navigate with Return. Accept relative paths, `~`, `$HOME`, `..` and file URLs. Opening a file should select it in its containing folder.
- **Sorting** — Support natural names, folders first, reversible headings and Shift-click for a secondary key. Remember sort and view per folder. Calculate folder sizes asynchronously on request.
- **Layouts** — Support List, Grid and Miller columns. Keep long names legible and drop optional columns on narrow screens. Use bounded thumbnail decoding and preserve the preview splitter.
- **Previews** — Provide readable code with line numbers and highlighting, images that retain their aspect ratio, and metadata for other items. Discard stale worker responses when selection changes.
- **Tags** — Read and write Finder tags as native metadata, preserve unknown tags and colors, and use Spotlight for tag result sets.
- **Tabs** — Keep separate history, filter, scroll and selection. Reveal the active tab even when the strip overflows. Refresh changed files and restore the session on launch.

## Commands and file safety

- Type to select a prefix, use ⌘F to filter, ⌘P to find below the current directory and ⌘K for actions. Background scans should cancel when the query changes.
- Support multi-select, clipboard transfers, drag and drop in both directions, safe conflict handling, Trash, Undo and bulk rename. Never overwrite an unrelated replacement during undo.
- Honor the source's permitted drag operations and Option-copy. Validate the whole batch before moving a file into a descendant.
- Support configurable terminal and editor actions. Keep user input separate from command execution.
- Register folder handling only after a user explicitly selects and confirms the default-viewer action. Provide a way to restore Finder.

## Performance goals

Keep filesystem operations off the UI thread. Use batched metadata reads, cached sort keys, index projections, virtual rows, a bounded image cache and reusable Metal backing storage. Separate the cost of making a window visible from listing completion and decoding thumbnails.

The original targets remain useful for future profiling.

- First frame under 150 ms and a 10,000-entry listing under 50 ms
- Re-sort 100,000 entries in under 30 ms
- Arrow-key navigation at 120 frames per second
- Text preview under 16 ms and highlighting under 50 ms for 200 KB

## Verification

Run `factory/checks.sh`, `scripts/blood.sh run --release haven_file_perf.main` and `scripts/visual-check.sh`. Follow [the verification guide](../.claude/skills/verify/SKILL.md) for manual interactions that cannot be established from screenshots. Keep isolated fixture paths and user state separate. Never change a developer's system folder handler to run a test.
