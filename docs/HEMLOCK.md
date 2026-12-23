# Haven on Metal

Both the workspace and Settings use [Hemlock Ink](https://github.com/lpturmel/hemlock/tree/949b738d8d8b601ec718b77821ab484907f5d516/ink) and the [native Metal backend](https://github.com/lpturmel/hemlock/tree/949b738d8d8b601ec718b77821ab484907f5d516/native). The [previous release](BLOOD.md) used a CPU framebuffer and a final Metal copy. Haven now submits drawing commands and cached assets directly to a compute kernel that writes the drawable. There is no CPU window framebuffer or final blit on this path.

## How a frame runs

- [Startup](../app/main.blood) prepares the Metal pipeline on a worker while the main thread starts AppKit and installs menus. Only a pipeline for the same device and shader is reused. Settings shares this pipeline with the workspace.
- Blood computes layout, hit targets and virtual rows. The image worker decodes assets. CoreText shapes labels and provides glyph coverage on cache misses. CoreGraphics supplies reusable coverage for native rounded paths. Each window owns a shared command mapping and an atlas of reusable resources.
- Hemlock records clipped commands and bins them by tile. The GPU evaluates panel coverage, samples text, masks and images, blends layers in order and writes the final BGRA pixels once. The CPU submits asynchronously and waits for completion before reusing a mapping. Atlas overflow discards the incomplete recording and retries. The initial mapping is 2 MiB and the per-window growth limit is 256 MiB.
- The independent CPU drawing path remains available for reference tests. Swift and Python utilities run outside the application for validation. Haven and Hemlock require no Rust or external window toolkit.

## Reproduce

Install Blood 0.0.19 and the Xcode command line tools on an Apple silicon Mac. The following commands build the signed bundle, compare synthetic offscreen scenes and measure file operations.

```bash
factory/checks.sh
scripts/bundle-macos.sh
scripts/metal-bench.sh
scripts/blood.sh run --release haven_file_perf.main
```

[The frame comparison](../app/metal_tests.blood) runs with an isolated fixture and a real Metal device. It alternates the CPU and Metal renderer on identical view states. Both backends share the same decoded images. Each scene compares five warmup pairs and 31 timed pairs. Wall time includes command recording, GPU submission, waiting for completion and device timestamp queries. GPU execution time is also reported separately. Readback, pixel comparison, window presentation, preparation of the test data and pipeline compilation are outside frame timings.

For a whole-window and process comparison, use the previous signed build from [b1066f8](https://github.com/lpturmel/haven/commit/b1066f8589d615b6ed2eedaa91eab09550114cf0). Keep the two bundles on the same volume. Each run needs a fresh output directory.

```bash
swiftc -O scripts/hemlock-compare.swift -o target/compare
old=/path/to/previous/Haven.app
new=target/bundle/Haven.app
target/compare "$old" "$new" --out target/launch --metrics-only --runs 9 --warmups 1 --views list,overflow --tabs 20 --settle-ms 1200
target/compare "$old" "$new" --out target/large --metrics-only --runs 9 --warmups 1 --views list --extra-files 10000 --settle-ms 1200
target/compare "$old" "$new" --out target/paired --paired-captures --settle-ms 1500
```

The [comparison harness](../scripts/hemlock-compare.swift) starts apps sequentially for metrics and together for window captures. It compares every sRGB pixel including alpha, live disk readings and translucent areas. It exits with status 1 for a difference and status 2 for a harness error. Inspect each window pair when investigating differences.
