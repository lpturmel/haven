# Scene scheduling benchmark

Compare Haven's original GPUI scene code at `e158d78219dc03326407d257501372bb97a63e9f` with this checkout's Hemlock adapter and a local Blood build. The fixtures are synthetic. They exercise CPU work between receiving primitives and emitting ordered batch slices. They exclude the rest of the app, including filesystem access, text shaping, layout, GPU upload and rendering.

## Run

On macOS, install Blood 0.0.19, the Xcode command line tools, Python 3 and a Rust toolchain with edition 2024. Use a full Haven clone containing the baseline commit. Put a Hemlock checkout at the revision recorded in the adapter's Cargo.toml alongside it, or pass another source directory explicitly.

```sh
python3 scripts/scene-bench/run.py --hemlock ../hemlock
```

The script reads the baseline from Git, builds only Hemlock's dependency-free Rust bindings and Blood core in release mode, and compiles both scene implementations into one process with the same `rustc -O`. It uses a temporary directory. It reports a digest of the adapter scene, bindings and core sources so local changes are distinguishable.

## Workloads

- **List** includes a sidebar, toolbar, alternating backgrounds, 28 visible rows, file icons and four text columns.
- **Grid** includes 48 thumbnails on three textures and grouped filename glyphs.
- **Palette** draws the list, a full-window scrim and a command palette containing ten labels.
- **Tooltip** is a short single-label popup.
- **Mixed** stresses clipping, duplicate keys, nested layers, full-width tile IDs and two glyph textures.

As in Haven, the text fixtures submit a layer per line and use one sprite per visible glyph. Before measuring, the harness checks the GPUI recording against both implementations' full replays and the Hemlock recording. It compares every emitted batch and its ordered debug payloads, including draw depth, texture, tile and a unique submission identifier. Mismatches abort the run.

The adapter generator keeps the original recording, replay, ordering, sorting and batching methods. It extracts the original geometry operations and imports the original bounds tree. Lightweight data types stand in for platform values such as atlas records, colors and the unused native surface handle. It removes unrelated constructors and serialization derives. The fixtures use quads and both kinds of sprite.

## Read the output

Numbers separated by a slash are GPUI followed by Hemlock.

- `record` clears a reusable scene, submits the same typed primitives and layer boundaries, finishes it and consumes every batch.
- `replay` clears a reusable destination, replays a complete previous scene via each implementation's own replay path, finishes and consumes every batch.
- `median_cpu_us` is median macOS thread CPU time per iteration from 15 paired samples of 100 iterations each after warmup. The first implementation alternates between samples. `ratio` divides GPUI's median by Hemlock's. Change the sample count with `--samples` and the block length with `--iterations`.
- `retained_bytes` is the increase in live requested Rust heap bytes after recording and finishing one initially empty scene. It includes reusable vector capacity and previous-frame storage. It excludes stack, input fixture, allocator overhead, framework memory, non-Rust allocations and temporary sort buffers already released.
- `warm_replay_allocs` counts Rust allocator calls, including reallocations, in one replay after warmup. Both implementations use the same counting wrapper around the system allocator. Blood's planner borrows the Rust vectors and uses stack scratch.

Run on an idle machine when comparing changes. The clock excludes time off the CPU, but core assignment and thermal load still change throughput.
