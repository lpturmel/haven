# Haven startup CPU and memory

These measurements compare [Haven e528283](https://github.com/lpturmel/haven/commit/e52828351ffec379f5e0e1516fbd423d29ed379e) with [Haven b6f0a64](https://github.com/lpturmel/haven/commit/b6f0a64d8623fca77838bae344ce1d054150e91e), which pins [Hemlock 7eccfa0](https://github.com/lpturmel/hemlock/commit/7eccfa0981971dbc68cb2d729cef28a895800355). Both applications use Blood and render directly into Metal textures. The [original Metal benchmark](HEMLOCK.md) used a different baseline.

Across the eight workloads, median startup CPU time fell by **7.2% to 59.9%**, resident memory by **5.4% to 11.0%** and physical footprint by **9.8% to 40.9%**. The largest CPU change was in the directory with 10,007 items, from 457.2 ms to 183.2 ms. The first window appeared 1.6 to 30.5 ms later in six workloads. It appeared 2.4 ms sooner in Settings and in the large directory.

In the 72 measured launch pairs, both memory readings were lower every time. CPU time was lower in 69 pairs. The new build can populate the directory before the first window appears. The previous build opened the window before requesting the directory.

The stripped arm64 executable with an ad hoc signature shrank from 1,069,840 to **1,053,808 bytes**. The 16,032-byte saving is 1.5% of the previous executable. Both bundles contain the same application artwork.

## Startup results

Medians from nine launches per build per workload on an Apple M1 Max running macOS 27.0, Blood 0.0.19 and a 2× display. Each cell reads previous → current. Percentages use unrounded medians. Lower is better in every column.

| Workload | CPU time (ms) | Resident memory (MiB) | Physical footprint (MiB) | First window (ms) |
| --- | ---: | ---: | ---: | ---: |
| List | 181.8 → 157.3 (−13.5%) | 72.09 → 67.53 (−6.3%) | 59.38 → 37.20 (−37.3%) | 208.0 → 228.2 (+20.2 ms) |
| Grid | 183.7 → 164.7 (−10.3%) | 77.33 → 70.20 (−9.2%) | 59.42 → 39.56 (−33.4%) | 204.1 → 234.6 (+30.5 ms) |
| Columns | 173.6 → 159.1 (−8.3%) | 71.03 → 67.09 (−5.5%) | 55.17 → 37.03 (−32.9%) | 214.9 → 226.9 (+12.0 ms) |
| Home | 175.1 → 162.5 (−7.2%) | 76.55 → 68.16 (−11.0%) | 59.08 → 38.70 (−34.5%) | 201.7 → 219.6 (+17.9 ms) |
| Settings | 203.5 → 180.0 (−11.6%) | 75.41 → 69.16 (−8.3%) | 74.06 → 43.74 (−40.9%) | 253.5 → 251.1 (−2.4 ms) |
| Narrow List | 177.2 → 160.9 (−9.2%) | 71.12 → 67.23 (−5.5%) | 40.91 → 29.75 (−27.3%) | 218.7 → 220.3 (+1.6 ms) |
| 20 tabs | 185.3 → 163.1 (−12.0%) | 71.14 → 67.33 (−5.4%) | 40.89 → 29.80 (−27.1%) | 225.4 → 228.4 (+3.0 ms) |
| List + 10,000 files | 457.2 → 183.2 (−59.9%) | 75.66 → 71.20 (−5.9%) | 62.42 → 56.33 (−9.8%) | 218.0 → 215.6 (−2.4 ms) |

[All seven standard workloads](benchmarks/startup/workloads.json) and [the large directory](benchmarks/startup/large-directory.json) include individual samples in launch order. The standard project contains seven entries. The large case adds 10,000 empty text files to the same layout. The 20-tab case restores the final tab in a 900 × 560 window. Settings measures the process with both windows open.

### How to read the numbers

- Each build had one warmup per workload. The [harness](../scripts/hemlock-compare.swift) alternated launch order, ran one application at a time and gave each launch a fresh state directory. File contents, dates and settings were fixed. Caches on the machine stayed warm.
- The harness sampled `proc_pid_rusage` 1.2 seconds after detecting the requested window. CPU time sums the process’s user and system time from launch to that sample. It excludes work charged to other processes. Resident memory and physical footprint are snapshots, with different accounting for shared and compressed pages. Neither measurement gives the peak.
- First-window time runs from the launch request through the first matching on-screen window, including Launch Services and scheduling. A loading view can appear before file rows. The harness does not measure when the last icon arrives or when input first responds.
- These results describe background launches on this Mac. Other workloads, display scales, cold caches and concurrent activity can change them.

## What changed

- [Hemlock #12](https://github.com/lpturmel/hemlock/pull/12) starts each window with a 1 MiB Metal mapping, down from 2 MiB. On overflow, Haven drops stale entries and retries before allocating a larger mapping. The atlas packs coverage, and the icon worker keeps only source samples needed by the filter for heavily reduced icons. Text shaping and pixel rounding are unchanged.
- [Hemlock #13](https://github.com/lpturmel/hemlock/pull/13) encodes long transparent runs in two bytes. [Repacking the 174 embedded masks](../scripts/pack-masks.py) saved 28,268 bytes of data while preserving all 106,937 coverage values. Code, alignment and signing determine the final executable size.
- [Haven startup](../app/startup.blood) overlaps the first directory request with native setup and primes a bounded set of icons for the initial viewport. Once workers have no requests or replies, AppKit can wait longer while still waking on input.
- [Finder tag reads](../app/tag_loading.blood) follow visible rows and the focused item in directories above 400 entries. Scrolling coalesces during a read. Editing loads missing tags for the selection. Sorting by tag still reads the full snapshot. The saving in the large folder comes partly from deferring work until rows are needed.

## Pixel comparisons

Both releases opened the same fixture concurrently for capture. The comparison includes every sRGB pixel and its alpha channel, with zero tolerance. There are no ignored regions.

| Display | Seven regular windows | Large List | Changed pixels |
| --- | ---: | ---: | ---: |
| 1× | [5,190,400](benchmarks/startup/windows.json) | [967,200](benchmarks/startup/windows-large.json) | 0 |
| 2× | [20,761,600](benchmarks/startup/retina.json) | [3,868,800](benchmarks/startup/retina-large.json) | 0 |

Two checks of the [preceding build](https://github.com/lpturmel/haven/commit/3cbaead6af48c87ac184a33d1235ee5f48266465) caught changes in live disk space during other builds. [Home](benchmarks/startup/retina-live-disk.json) showed 59.3 GB versus 59.2 GB (1,192 pixels), then [Narrow List](benchmarks/startup/retina-live-narrow.json) showed 59.1 GB versus 58.9 GB (1,393 pixels). Inspection placed all differences inside those labels. That build passed a full repeat once compilation stopped. On the final executable the first [20-tab pair](benchmarks/startup/retina-live-tabs.json) also showed 58.8 GB versus 58.6 GB (738 pixels, all in that label). The table covers the fresh 2× run with the same live labels enabled. The reports include these earlier differences.

A separate [renderer check](benchmarks/startup/frames.json) compared the current Metal output against the current software reference on the same device. All 396 pairs across 11 scenes agreed on **535,046,400 pixels**, including 2× text and images. Each scene includes five warmup pairs and 31 timed pairs. The frame timings compare rendering backends within the current build. They do not measure a speedup between the two releases.

## Reproduce

Build both revisions with `scripts/bundle-macos.sh` in separate checkouts. Use Blood 0.0.19, a Metal device and a macOS session with window capture access. Keep both bundles on the same volume. The display number indexes `NSScreen.screens` from zero. Set `standard` and `retina` for the test machine. The harness creates fresh output directories and rejects an existing destination.

```bash
old=/path/to/e528283/target/bundle/Haven.app
new=target/bundle/Haven.app
standard=0
retina=1

BLOOD_NO_VERDICT_CACHE=1 factory/checks.sh
scripts/bundle-macos.sh
python3 scripts/pack-masks.py --check
scripts/metal-bench.sh
scripts/blood.sh run --release haven_file_perf.main
swiftc -O scripts/hemlock-compare.swift -o target/compare

target/compare "$old" "$new" --display "$retina" --metrics-only --runs 9 --warmups 1 --settle-ms 1200 --out target/workloads
target/compare "$old" "$new" --display "$retina" --metrics-only --runs 9 --warmups 1 --settle-ms 1200 --views list --extra-files 10000 --out target/large-directory
for display in "$standard" "$retina"; do
  target/compare "$old" "$new" --display "$display" --paired-captures --settle-ms 1500 --out "target/windows-$display"
  target/compare "$old" "$new" --display "$display" --paired-captures --settle-ms 2000 --views list --extra-files 10000 --out "target/large-windows-$display"
done
```
