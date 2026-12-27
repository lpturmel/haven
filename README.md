# Haven

A keyboard-first file manager for Apple silicon Macs, written in Blood with [Hemlock](https://github.com/lpturmel/hemlock).

Haven presents folders as virtual lists, thumbnail grids and columns. Hemlock draws into Metal window textures and keeps the native macOS sidebar material. You can pin folders, browse mounted volumes, manage Finder tags, preview images and code, search, and restore tabs. File and image workers keep filesystem work off the UI thread.

## Build

Install [Blood 0.0.19](https://github.com/anomalyco/blood), Git and the Xcode command line tools. The first build fetches the exact Hemlock commit in [hemlock.rev](hemlock.rev). For an offline build set `HEMLOCK_REPO` to an existing Git clone with that commit. To override the compiler set `BLOOD` to its executable path.

```bash
scripts/bundle-macos.sh
open -n --env HAVEN_STATE_DIR="$(mktemp -d)" target/bundle/Haven.app
```

The release build uses size optimization and full link-time optimization. The bundle is signed locally. The command above starts an isolated session. Launch normally to use the saved session under Application Support. See [startup CPU and memory measurements](docs/STARTUP.md) and [how Haven renders with Metal](docs/HEMLOCK.md).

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
factory/checks.sh
scripts/blood.sh run --release haven_file_perf.main
scripts/browse-bench.sh
scripts/metal-bench.sh
VISUAL_WINDOW_ONLY=1 PROFILE=release scripts/visual-check.sh
```

The [browsing benchmark](docs/BROWSING.md) times the workspace and file workers in a temporary project with 20,000 files. It uses the packaged app’s release flags.

The frame benchmark needs a Metal device. It compares every byte of the offscreen CPU and GPU frames, reports completed frame times, and exits with an error on any difference.

## Keys

| Keys | Action |
|---|---|
| `↑ ↓`, `⇧↑ ⇧↓` | Move the selection / extend it |
| `↩`, `⌘↓` | Open |
| `⌘↑`, `⌘[ ⌘]` | Enclosing folder / back and forward |
| `⌘L` | Edit the path. Tab completes a shared prefix and Return opens the path. Relative paths on Start begin in your home folder. |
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
| `⌥⌘R` | Show the selection or current folder in Finder |
| `⌥⌘T`, `⌥⌘E` | Open in Terminal / editor |

## Known limitations

- The `public.folder` handler change takes effect the next time LaunchServices refreshes, which may require logging out and back in.
