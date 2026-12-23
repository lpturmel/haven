# Initial Blood release

These results describe [the first all-Blood build](https://github.com/lpturmel/haven/tree/b1066f8589d615b6ed2eedaa91eab09550114cf0). See [the current renderer](HEMLOCK.md) for Metal results.

Haven runs as a Blood executable. The application imports the three Hemlock packages at the commit in `hemlock.rev`. AppKit, CoreText, CoreGraphics, ImageIO and Metal are system frameworks. No external language shim or precompiled host is linked. The scripts under `scripts/` perform packaging and validation outside the application.

- `hemlock.native` owns the window, event queue, pasteboard, menus and Metal command submission. Drawing takes place on a shared BGRA surface. The Metal blit presents the result. Glyph rasterization and compositing use the CPU.
- `hemlock.ink` draws panels, vectors, native icons, thumbnails and shaped text. The cache bounds idle images and decodes on a worker. Visible surfaces and the operating system's caches are separate from that budget.
- `hemlock` routes clipped hits, field edits and selection, and computes virtual row ranges.
- `app/` implements the workspace, menus, file views, previews, overlays and settings. `plans/` computes responsive geometry.
- `files/` performs batched metadata reads and natural sorting, maps filters to row indices and handles async file changes and undo. A separate scanner serves recursive requests. Syntax highlighting uses a lexical scanner.

## Signed release measurements

The signed arm64 executable shrank from **26,353,792 to 1,445,936 bytes** (94.5%). These are executable sizes, excluding the app icon, bundle metadata and compression. The reference is [Haven at 6d77a7f](https://github.com/lpturmel/haven/commit/6d77a7f3cca5d2e2c3fa5c3d838d630aec260f73), the previous hybrid build. The new build uses [Haven at 297569b](https://github.com/lpturmel/haven/commit/297569bde98838f2b604c2b7e5cccbb5530caf49) and [Hemlock at c205c9b](https://github.com/lpturmel/hemlock/commit/c205c9b4ceaa6293b29380ced81dbb06c1b47767) with Blood 0.0.19 and `--release --opt s`. Both bundles were extracted on the same volume on Apple silicon running macOS 27.0.

Each cell shows the reference median followed by the Blood median. The harness alternated which app ran first and measured nine launch pairs after a warmup pair for each workload. The standard folder contains three directories and four files.

| Workload | First visible window (ms) | Resident memory (MiB) | Physical footprint (MiB) | CPU time (ms) |
| --- | ---: | ---: | ---: | ---: |
| List | 274.2 → 226.9 | 101.94 → 71.27 | 53.17 → 32.80 | 207.8 → 178.7 |
| 20 tabs | 296.0 → 242.0 | 102.19 → 69.30 | 46.55 → 27.49 | 211.0 → 172.6 |
| 10,000 extra files | 311.9 → 249.3 | 111.33 → 74.52 | 60.17 → 36.47 | 485.1 → 451.5 |

With 10,000 extra files, the first visible window arrived 20.1% sooner. Resident memory fell 33.1%, physical footprint 39.4% and cumulative CPU time 6.9%. Inspect [the List and 20-tab samples](benchmarks/list-and-tabs.json) and [the large directory samples](benchmarks/large-directory.json) for run-to-run variation.

Timing starts with the launch request and ends when macOS reports a visible window. File rows and thumbnails may finish later. The harness reads `proc_pid_rusage` 1.2 seconds after finding the window. CPU time includes user and system work. Resident memory counts shared pages, while physical footprint estimates memory charged to the process. These observations on a busy desktop do not establish peak memory, frame rate or the time to finish painting every row.

### File operations

In a separate nine-sample [Blood benchmark](../bench/main.blood), a directory of 20,000 one-byte files took 50.69 ms to list and naturally sort with `getattrlistbulk` and 137.52 ms with the `fstatat` fallback. Both are paths in the new build. Projecting by name took 0.172 ms and sorting by modification time then name took 2.123 ms on the bulk path. The lexical highlighter processed 200,160 bytes across 4,448 lines in 0.902 ms. Highlighting can classify some syntax differently from the previous parser.

## Whole-window comparison

The harness compares every pixel, including alpha, after converting both captures to sRGB. It uses no masks or tolerances. The first run had **4 differing pixels out of 5,190,400**. All four fell on edges of the empty preview label. Each channel differed by at most 2 on a scale of 0 to 255. The following counts include every repeat of the packaged build comparison. Links open the raw reports.

| Launch mode and delay | List | Grid | Columns | Home | Settings | Narrow List | 20 tabs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Paired, 1.5 s](benchmarks/windows.json) | 1 | 0 | 0 | 0 | 0 | 1 | 2 |
| [Paired, 1.2 s](benchmarks/repeat.json) | 0 | 1 | 0 | 0 | 0 | 133,722 | 133,721 |
| [Paired repeat, 1.5 s](benchmarks/repeat-1500.json) | 1 | 0 | 0 | 0 | 0 | 133,722 | 133,722 |
| [One at a time, 1.5 s](benchmarks/separate.json) | 0 | 1 | 534 | 634 | 0 | 536 | 535 |

Strict equality remains unverified. In both paired repeats the translucent sidebar and outer border also differed in the two 900 × 560 windows. These areas matched when the apps ran one at a time. In that run, live disk capacity changed between launches, accounting for 2,236 of 2,240 differences. Four text pixels remained. The reference itself changed at some text edges across runs. A [control using two copies of the reference](benchmarks/reference-control.json) matched within each pair for List and Narrow List.

Comparisons cover these seven states at 1×. Other scales, interactive overlays and all possible file previews are outside this sample. The [independent validation](https://github.com/lpturmel/haven/pull/25#issuecomment-7997502489) covers additional scenarios and lists outstanding manual checks.

## Reproduce

Run `factory/checks.sh`, then `scripts/bundle-macos.sh`. The first build fetches the pinned Hemlock sources. Supply the signed reference bundle from `6d77a7f` on the same volume. The comparison tool uses synthetic folders and isolated state and captures the test windows only. Each invocation needs a new output directory.

```bash
swiftc -O scripts/hemlock-compare.swift -o target/compare
old=/path/to/previous/Haven.app
new=target/bundle/Haven.app
target/compare "$old" "$new" --out target/launch --metrics-only --runs 9 --warmups 1 --views list,overflow --tabs 20 --settle-ms 1200
target/compare "$old" "$new" --out target/large --metrics-only --runs 9 --warmups 1 --views list --extra-files 10000 --settle-ms 1200
scripts/blood.sh run --release haven_file_perf.main
```

Run the two visual checks individually. Exit status 1 indicates differing pixels. Status 2 indicates a harness error. Paired capture starts both releases together to minimize changes in the volume readings. Sequential capture lets each window use the same desktop without the other release behind it.

```bash
target/compare "$old" "$new" --out target/paired --paired-captures --settle-ms 1500
target/compare "$old" "$new" --out target/separate --settle-ms 1500
```
