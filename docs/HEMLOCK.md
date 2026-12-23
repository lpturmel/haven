# Native Haven

Haven runs as a Blood executable. The application imports the three Hemlock packages at the commit in `hemlock.rev`. AppKit, CoreText, CoreGraphics, ImageIO and Metal are system frameworks. No external language shim or precompiled host is linked. The scripts under `scripts/` perform packaging and validation outside the application.

- `hemlock.native` owns the window, event queue, pasteboard, menus and Metal command submission. Drawing takes place on a shared BGRA surface. The Metal blit presents the result. Glyph rasterization and compositing use the CPU.
- `hemlock.ink` draws panels, vectors, native icons, thumbnails and shaped text. The cache bounds idle images and decodes on a worker. Visible surfaces and the operating system's caches are separate from that budget.
- `hemlock` routes clipped hits, field edits and selection, and computes virtual row ranges.
- `app/` implements the workspace, menus, file views, previews, overlays and settings. `plans/` computes responsive geometry.
- `files/` performs batched metadata reads and natural sorting, maps filters to row indices and handles async file changes and undo. A separate scanner serves recursive requests. Syntax highlighting uses a lexical scanner.

## Reproduce

Run `factory/checks.sh`, then `scripts/bundle-macos.sh`. The first build fetches a pinned Git commit. A previous signed build at `6d77a7f` is the reference. Keep both bundles on the same volume. These commands use synthetic folders and isolated state. They capture the application window only.

```bash
swiftc -O scripts/hemlock-compare.swift -o target/compare
target/compare /path/to/previous/Haven.app target/bundle/Haven.app --out target/pixels --paired-captures
target/compare /path/to/previous/Haven.app target/bundle/Haven.app --out target/launch --metrics-only --runs 9 --warmups 1 --views list,overflow
target/compare /path/to/previous/Haven.app target/bundle/Haven.app --out target/large --metrics-only --runs 9 --warmups 1 --views list --extra-files 10000
scripts/blood.sh run --release haven_file_perf.main
```

Every comparison needs a new output directory. A nonzero exit from a paired comparison means the run failed or pixels differ, including dynamic free-space text. Inspect both images. Window discovery is the first visible window, which can precede asynchronous row or thumbnail completion.
