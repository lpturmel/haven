# Haven on Metal

Both the workspace and Settings use [Hemlock Ink](https://github.com/lpturmel/hemlock/tree/83d1431340d7d3e7a9395c0ca3bffbf114238efa/ink) and the [native Metal backend](https://github.com/lpturmel/hemlock/tree/83d1431340d7d3e7a9395c0ca3bffbf114238efa/native). The [previous release](BLOOD.md) used a CPU framebuffer and a final Metal copy. Haven now submits drawing commands and cached assets directly to a compute kernel that writes the drawable. There is no CPU window framebuffer or final blit on this path.

## How a frame runs

- [Startup](../app/main.blood) prepares the Metal pipeline on a worker while the main thread starts AppKit and installs menus. Only a pipeline for the same device and shader is reused. Settings shares this pipeline with the workspace.
- Blood computes layout, hit targets and virtual rows. The image worker decodes assets. CoreText shapes labels and provides glyph coverage on cache misses. CoreGraphics supplies reusable coverage for native rounded paths. Each window owns a shared command mapping and an atlas of reusable resources.
- A folder refresh keeps the displayed snapshot interactive until the new listing arrives. Path-specific icons and thumbnails use the file modification time and size from that listing. Ink keeps the existing pixels on screen while decoding a changed file. Generic file-type icons stay cached across refreshes.
- Hemlock records clipped commands and bins them by tile. The GPU evaluates panel coverage, samples text, masks and images, blends layers in order and writes the final BGRA pixels once. The CPU submits asynchronously and waits for completion before reusing a mapping. Atlas overflow discards the incomplete recording and retries. The initial mapping is 1 MiB and the per-window growth limit is 256 MiB.
- The independent CPU drawing path remains available for reference tests. Swift and Python utilities run outside the application for validation. Haven and Hemlock require no Rust or external window toolkit.

## Startup and memory

The [startup comparison](STARTUP.md) measures two Metal builds of Haven. It covers memory, process CPU, window launch time and size, with full-window pixel checks at 1× and 2×.

## Original Metal release measurements

Tested on an Apple M1 Max running macOS 27.0 with Blood 0.0.19. The comparison starts from [Haven b1066f8](https://github.com/lpturmel/haven/commit/b1066f8589d615b6ed2eedaa91eab09550114cf0), which already used Blood for the application and a software renderer. The first Metal release used [Hemlock 949b738](https://github.com/lpturmel/hemlock/commit/949b738d8d8b601ec718b77821ab484907f5d516).

### Visual parity

- **Seven packaged windows.** All 5,190,400 pixels matched with no masking or tolerance. The [window results](benchmarks/metal/windows.json) cover List, Grid, Columns, Home, Settings, a narrow List and 20 tabs at 1×.
- **396 offscreen frame pairs.** All 535,046,400 pixels matched in eleven scenes, including scrolling, selection, text, images and two 2× cases. These comparisons include the five warmup pairs in each scene.
- [Independent validation](https://github.com/lpturmel/haven/pull/26#issuecomment-7999133192) reproduced the offscreen result and inspected the visual suite, including a 957 × 611 List with font smoothing disabled. Physical Retina display checks, live desktop contrast and manual interactions remain unverified in this run.

### Completed frame times

Both renderers ran in the same release test executable. Median time to complete an offscreen frame fell by **59.8% to 89.0%**. Each row summarizes 31 timed pairs. The 95th percentile uses the nearest rank. [Frame samples](benchmarks/metal/frames.json) also include device execution time in nanoseconds.

| Scene | CPU median (ms) | Metal median (ms) | Reduction | CPU p95 (ms) | Metal p95 (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| List | 4.638 | 1.186 | 74.4% | 5.011 | 1.825 |
| Grid | 7.026 | 1.959 | 72.1% | 8.707 | 3.247 |
| Columns | 4.627 | 1.739 | 62.4% | 7.288 | 2.847 |
| Home | 3.420 | 1.111 | 67.5% | 5.111 | 2.120 |
| Narrow List | 2.763 | 0.980 | 64.5% | 4.843 | 1.761 |
| 20 tabs | 2.860 | 0.947 | 66.9% | 3.446 | 1.203 |
| Code preview | 8.456 | 1.387 | 83.6% | 10.060 | 1.775 |
| Settings | 1.260 | 0.507 | 59.8% | 2.187 | 0.761 |
| Command palette | 7.426 | 1.401 | 81.1% | 8.314 | 2.001 |
| List at 2× | 12.345 | 1.840 | 85.1% | 37.114 | 4.474 |
| Image preview and grid at 2× | 24.546 | 2.692 | 89.0% | 26.341 | 3.630 |

### Signed applications

The arm64 executable shrank **26.0%**, from 1,445,936 to 1,069,840 bytes. The build also changed from `--release --opt s` to `--release --opt z --lto full`, so this measures the combined effect of the renderer and build changes.

The table shows the previous build → the Metal build. Medians come from nine pairs with alternating launch order after one warmup pair. Launch time includes Launch Services and ends when macOS reports the first visible window. Each sample records process memory and cumulative process CPU time 1.2 seconds later. The desktop was in use, so short timing differences may reflect scheduling noise.

| Workload | First visible window (ms) | Resident memory (MiB) | Physical footprint (MiB) | CPU time (ms) |
| --- | ---: | ---: | ---: | ---: |
| List | 230.5 → 229.6 | 71.05 → 69.62 | 32.56 → 32.86 | 184.4 → 186.0 |
| 20 tabs | 240.3 → 232.5 | 69.11 → 69.25 | 26.97 → 27.11 | 174.8 → 185.9 |
| 10,000 extra files | 253.0 → 231.6 | 74.45 → 72.92 | 36.06 → 36.44 | 491.4 → 470.4 |

The [List and 20-tab samples](benchmarks/metal/list-and-tabs.json) show similar launch medians and higher startup CPU time. With [10,000 extra files](benchmarks/metal/large-directory.json), the median first window appeared 21.4 ms earlier and CPU time fell by 21.1 ms. Resident memory fell for both List workloads and rose slightly for 20 tabs. Physical footprint rose by 0.14 to 0.38 MiB across all three workloads.

## Reproduce

Install Blood 0.0.19 and the Xcode command line tools on an Apple silicon Mac. The following commands build the signed bundle, compare synthetic offscreen scenes and measure file operations.

```bash
factory/checks.sh
scripts/bundle-macos.sh
scripts/metal-bench.sh
scripts/blood.sh run --release haven_file_perf.main
```

[The frame comparison](../app/metal_tests.blood) runs with an isolated fixture and a real Metal device. It alternates the CPU and Metal renderer on identical view states. Both backends share the same decoded images. Each scene compares five warmup pairs and 31 timed pairs. Wall time includes command recording, GPU submission, waiting for completion and device timestamp queries. GPU execution time is also reported separately. Readback, pixel comparison, window presentation, preparation of the test data and pipeline compilation are outside frame timings.

To reproduce the original comparison, build [Haven e528283](https://github.com/lpturmel/haven/commit/e52828351ffec379f5e0e1516fbd423d29ed379e) as the candidate. Use the signed baseline from [b1066f8](https://github.com/lpturmel/haven/commit/b1066f8589d615b6ed2eedaa91eab09550114cf0). Keep the two bundles on the same volume. Each run needs a fresh output directory.

```bash
swiftc -O scripts/hemlock-compare.swift -o target/compare
old=/path/to/previous/Haven.app
new=target/bundle/Haven.app
target/compare "$old" "$new" --out target/launch --metrics-only --runs 9 --warmups 1 --views list,overflow --tabs 20 --settle-ms 1200
target/compare "$old" "$new" --out target/large --metrics-only --runs 9 --warmups 1 --views list --extra-files 10000 --settle-ms 1200
target/compare "$old" "$new" --out target/paired --paired-captures --settle-ms 1500
```

The [comparison harness](../scripts/hemlock-compare.swift) starts apps sequentially for metrics and together for window captures. It compares every sRGB pixel including alpha, live disk readings and translucent areas. It exits with status 1 for a difference and status 2 for a harness error. Inspect each window pair when investigating differences.
