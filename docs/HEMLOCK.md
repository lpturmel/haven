# Haven on Hemlock

Haven uses the [Hemlock](https://github.com/lpturmel/hemlock) Blood core through its native bindings. Cargo pins that dependency in `vendor/gpui/Cargo.toml`. The checkout builds without a sibling source tree. It needs Apple silicon macOS, Blood 0.0.19, Rust and the Xcode command line tools.

## Where a frame runs

1. The Rust application owns files, selection by path and platform integration. A directory has one sorted collection. Filtering projects into it by index. Rows share it, and a drag freezes its selected paths when it starts. The columns view retains the ancestor chain and one adjacent folder preview.
2. [Blood views](../crates/haven/ui) compute tab overflow, scrolling and spacers, collapsed breadcrumbs, adaptive list columns, grid metrics, and which panels or empty states to present. Cargo builds this package with its own runtime prefix. [The view bindings](../crates/haven/src/hemlock_views.rs) check C struct sizes. Hemlock supplies keyboard targets, selection ranges, virtual row ranges and pointer routing.
3. Hemlock plans depths and stable GPU batches from clipped draw records. The host stores a single copy of each primitive. A frame replay follows the previous plan's slots back to the original payloads. The old bounds tree and merge iterator have been removed.
4. [The host](../vendor/gpui/HAVEN_PATCHES.md) is still a substantial Rust fork of GPUI 0.2.2. It provides the element tree, Taffy, AppKit windows, CoreText shaping, Metal shaders, entities, actions and the test platform. Using these paths preserves Haven's text smoothing, vibrancy and drag handling. The application has not moved to Hemlock's standalone Blood desktop window API.

The Mac renderer allocates path resources on demand. Grid and preview share full-resolution image decodes with up to four in flight. The cache evicts idle data against a soft 128 MiB and 512-entry budget. Visible frames can exceed it. The separate native thumbnail cache tracks 192 MiB. Neither budget caps total application memory.

## Reproduce the comparison

Use a full clone with the original Haven commit. Building a separate worktree leaves the active checkout unchanged. Launches use isolated state directories. The harness captures only the test windows, writes unmasked pixel differences to `report.json`, and exits with status 1 on any pixel change. A live disk capacity reading can change between launches. Always inspect the two images and the reported difference rectangle.

```sh
git worktree add --detach ../haven-original e158d78219dc03326407d257501372bb97a63e9f
(cd ../haven-original && scripts/bundle-macos.sh --locked)
scripts/bundle-macos.sh --locked
swiftc -O scripts/hemlock-compare.swift -o target/hemlock-compare
old=../haven-original/target/bundle/Haven.app
new=target/bundle/Haven.app
target/hemlock-compare "$old" "$new" --out target/parity --paired-captures --settle-ms 1700
target/hemlock-compare "$old" "$new" --out target/perf --metrics-only \
    --views list,overflow --tabs 20 --warmups 1 --runs 7 --settle-ms 1200
target/hemlock-compare "$old" "$new" --out target/large --metrics-only \
    --views list --extra-files 10000 --warmups 1 --runs 7 --settle-ms 2000
```

Choose new output directories for each run. With `--paired-captures` the two builds launch together to minimize changes to the live volume readings. The harness reports image differences only in this mode. For performance measurements it starts one application at a time, alternates order within each pair and reports medians.

Launch time ends when the window becomes visible to WindowServer. After the requested settling time, `proc_pid_rusage` samples resident memory, physical footprint and cumulative user plus system CPU time. Physical footprint is macOS’s estimate of memory charged to the process. RSS also counts shared resident pages. These measurements cannot establish the time to first completed paint, frame rate or peak memory.

## CPU scene measurements

The [scene benchmark](../scripts/scene-bench) compares both implementations in one process and verifies the draw order, depth, payloads and texture batches before timing. Run it with a separate Hemlock checkout at the pinned revision.

```sh
python3 scripts/scene-bench/run.py --hemlock ../hemlock
```

On Apple silicon with Rust 1.100.0, Blood 0.0.19 and Hemlock `4731dfa`, these are the medians of 15 paired samples, each with 100 frames. Times are thread CPU microseconds per frame. Memory is the number of retained bytes requested from the Rust allocator for one finished scene. It excludes the GPU, the input fixture and allocator overhead. Each pair shows original → Hemlock.

| Workload | Record (µs) | Replay (µs) | Retained bytes | Allocations on warm replay |
| --- | ---: | ---: | ---: | ---: |
| List | 124.809 → 78.783 | 141.485 → 86.344 | 602,384 → 373,892 | 2 → 0 |
| Grid | 57.335 → 46.918 | 68.594 → 48.080 | 314,256 → 194,012 | 2 → 0 |
| Palette | 140.844 → 85.944 | 154.454 → 105.068 | 602,384 → 381,944 | 3 → 0 |
| Tooltip | 0.244 → 0.380 | 0.370 → 0.395 | 5,296 → 3,540 | 0 → 0 |
| Mixed | 133.125 → 100.656 | 133.566 → 99.033 | 602,384 → 374,684 | 2 → 0 |

All five fixtures produced identical ordered payloads and texture batches. List, grid and palette scenes retained 36.6–38.3% less Rust heap. The 15-command tooltip paid an additional 0.136 µs to record and 0.025 µs to replay. This benchmark measures the scheduler in isolation. See the application comparison for end-to-end measurements.

## Application measurements

The release at `d563f65` used the same Apple silicon Mac and Rust 1.100.0 as the original `e158d78`. The signed executable shrank from 32,845,424 to 26,353,792 bytes (19.8%). Stripping and signing the original in the same way gave 28,012,752 bytes, so the difference after equal stripping was 5.9%. Size changes include the code, dependency features, release profile and packaging.

The seven paired window captures matched byte for byte. Across List, Grid, Columns, Home, Settings, narrow List and a 20-tab strip there were zero differences in 5,190,400 pixels. Both bundles used the same synthetic folder. The comparisons include the entire window and exclude the desktop. They do not cover every application state.

For the following measurements, stage the two signed bundles in sibling folders on the same volume and use `--runs 9` in the two metrics commands above. Each cell gives the original median followed by Hemlock's.

| Workload | Window visible (ms) | Resident memory (MiB) | Physical footprint (MiB) | Process CPU (ms) |
| --- | ---: | ---: | ---: | ---: |
| List | 354.6 → 357.1 | 102.61 → 101.92 | 54.44 → 53.94 | 244.8 → 246.0 |
| 20 tabs | 333.1 → 332.8 | 103.23 → 101.52 | 49.64 → 48.20 | 252.8 → 249.2 |
| 10,000 extra files | 407.9 → 379.3 | 117.95 → 111.86 | 68.88 → 62.31 | 547.1 → 485.0 |

These runs were on a busy development machine. The memory reduction was most visible in large directories. Window timing varied enough that a general startup improvement is unproven. In a separate seven-pair run using the original checkout and a temporary bundle directory, the new build took 14–21 ms longer to appear. Repeating with both apps in neighboring directories gave the table above. The optional 120 ms highlighting budget also varied with load, taking 136 ms in one run and 76 ms in a later run. Keep the raw JSON reports for any new comparison.
