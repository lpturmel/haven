# Haven

A fast, keyboard-first file manager for macOS, built with [Hemlock](https://github.com/lpturmel/hemlock), Blood and Rust.

- Frosted-glass sidebar, a rounded dark main card, and tabs.
- **Path bar** showing breadcrumbs of the resolved absolute path.
  - Click it or press `⌘L` to edit. It accepts `~`, `$VARS`, `..`, relative paths and `file://` URLs, with Tab completion.
- **Start page** with pinned files and folders, drives with capacity bars, and recently used files.
  - Recents come from Spotlight plus Haven's own history.
- **Native Finder tags**, stored in the `_kMDItemUserTags` xattr.
  - Edit them with `⌃T`. A tag view lists every tagged file through Spotlight.
- **Views:** list with multi-key sorting (⇧-click a header to add a secondary key), grid with thumbnails, and Miller columns.
  - The preview pane uses **tree-sitter** highlighting for 18 languages.
- **Power features:**
  - `⌘K` command palette and `⌘P` gitignore-aware fuzzy find.
  - Type-to-select and a `⌘F` folder filter.
  - Batch copy/move/trash with a progress HUD and conflict handling.
  - Undo, bulk rename (regex, numbering, case), and open in Terminal/editor.
- Can be the system's default file viewer (`NSFileViewer`) and folder handler.

## Build

Use Apple silicon macOS, Xcode command line tools, stable Rust with edition 2024 and [Blood 0.0.19](https://github.com/anomalyco/blood). Cargo builds the pinned Hemlock core and Haven's own Blood views automatically. It uses `BLOOD` if set to an absolute compiler path, then `~/.blood/bin/blood`, then `blood` on PATH. The first build needs access to GitHub and crates.io.

Hemlock handles scene ordering, GPU batch planning, hit testing and virtual ranges. Haven's Blood code lays out the tab strip, breadcrumbs, list and grid. The Rust host still uses a local GPUI 0.2.2 fork for elements, events, text, AppKit and Metal. See [the port and its measurements](docs/HEMLOCK.md) and [host history](vendor/gpui/HAVEN_PATCHES.md).

```bash
cargo run -p haven                  # dev
scripts/bundle-macos.sh             # release Haven.app in target/bundle/
cp -R target/bundle/Haven.app /Applications/
scripts/haven ~/some/folder         # CLI shim (put it on your PATH)
```

The bundle uses `assets/AppIcon.icns` for Finder and the Dock. The 1024×1024
master is `assets/AppIcon.png`. It is full-bleed, opaque square artwork: macOS
applies the rounded squircle mask itself. Don't bake in rounded corners or a
transparent margin, or macOS 26+ shrinks the icon onto a grey plate. Regenerate
the `.icns` from the master when changing the icon:

```bash
mkdir AppIcon.iconset
for s in 16 32 128 256 512; do
  sips -z $s $s assets/AppIcon.png --out AppIcon.iconset/icon_${s}x${s}.png
  sips -z $((s*2)) $((s*2)) assets/AppIcon.png --out AppIcon.iconset/icon_${s}x${s}@2x.png
done
iconutil -c icns -o assets/AppIcon.icns AppIcon.iconset && rm -r AppIcon.iconset
```

## Test

```bash
(cd crates/haven/ui && blood check && blood test)
cargo test --workspace
cargo test --release -p haven-core --test perf -- --ignored --nocapture
cargo test --release -p haven-highlight --test perf -- --ignored --nocapture
```

## Keys

| Keys | Action |
|---|---|
| `↑ ↓`, `⇧↑ ⇧↓` | Move the selection / extend it |
| `↩`, `⌘↓` | Open |
| `⌘↑`, `⌘[ ⌘]` | Enclosing folder / back and forward |
| `⌘L` | Edit the path |
| `⌘F` | Filter the folder |
| `⌘P` | Fuzzy find |
| `⌘K` | Command palette |
| `⌘T`, `⌘W`, `⇧⌘T`, `⌘1…9` | New tab / close tab / reopen tab / jump to tab |
| `⌥⌘1/2/3` | List / grid / columns |
| `Space` | Toggle preview |
| `⇧⌘.` | Show hidden files |
| `F2` or `⇧↩` | Rename |
| `⇧⌘R` | Bulk rename |
| `⌃T` | Edit tags |
| `⌃⌘T` | Pin to sidebar |
| `⌘C ⌘X ⌘V` | Copy, cut and paste files |
| `⌘D` | Duplicate |
| `⌘⌫` | Move to Trash |
| `⌘Z` | Undo |
| `⇧⌘C` | Copy path |
| `⌥⌘T`, `⌥⌘E` | Open in Terminal / editor |

## Known limitations

- The `public.folder` handler change takes effect the next time LaunchServices refreshes, which may require logging out and back in.
