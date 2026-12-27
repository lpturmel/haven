# Large folder performance

Run `scripts/browse-bench.sh` on macOS to measure Haven’s workspace and filesystem workers. It uses the same Blood flags as the bundled app (`--release --opt z --lto full`). It creates a temporary folder with 20,000 small files across eight extensions and a hidden `.gitignore`, warms up once, and reports medians over nine passes. Each pass checks the results, including the number of matching rows, excluded files and total bytes.

## Type to select in a file list

These measurements use the same 20,000-file fixture with previews off. The benchmark sends one key at a time through the workspace, checks the selected row and clears the selection between queries. It measures keyboard handling and scrolling calculations, excluding typing delays and drawing.

| Input | Before | After | Speedup |
| --- | ---: | ---: | ---: |
| Type `Report 19999` to select the last row | 921 µs | 192 µs | 4.80× |
| Type `z` with no matching filename | 924 µs | 61 µs | 15.15× |

Each cell is the median of five nine-pass medians with alternating build order on Apple silicon using Blood 0.0.22. Both versions used the [same starting point](https://github.com/lpturmel/haven/commit/cb3422b02d3d75ed2e62d1ab976985cd9c617051) and benchmark code. Only the prefix matcher changed. To repeat the comparison on the merged release, copy `browse/main.blood` into a checkout of `f80a9e5` and run `scripts/browse-bench.sh` in both checkouts.

The old matcher lowercased each full filename as it searched. The new one checks the first byte of an ASCII name first and compares only the typed prefix. It compares Unicode characters individually because a character can change its byte length when lowercased. A test enforces zero heap allocations and buffer copies per filename comparison.

## Path completion

Compared with [49e14da](https://github.com/lpturmel/haven/commit/49e14da), using the same benchmark and release flags on both builds. Each value is the median of three nine-pass medians with alternating run order on the same Apple silicon Mac with Blood 0.0.22. The filesystem cache was warm. Each pass first requests suggestions in an empty directory so the worker has to read the 20,000 names again.

| Path field workload | Before (ms) | After (ms) | Speedup |
| --- | ---: | ---: | ---: |
| First request for `Rep` | 13.374 | 9.481 | 1.41× |
| Type the remaining nine characters of `Report 12345` | 115.606 | 5.132 | 22.53× |

The second row totals nine round trips to the worker, waiting for each reply. These timings exclude typing delays, AppKit polling and drawing. The worker reads names in directory order, keeps the best 64 suggestions and checks all prefix matches for Tab. It reuses one directory's names and lowercase keys for up to two seconds if the directory identity and metadata still match. It checks symlink targets on every query. Directories with over 32,768 entries or more than 2 MiB of name bytes get a fresh scan on every edit.

## Earlier browsing measurements

The starting point was [9027e8c](https://github.com/lpturmel/haven/commit/9027e8c). This comparison predates the path completion changes. Both builds used Blood 0.0.22 on the same Apple silicon Mac running macOS 27. Each column gives the median of three independent nine-pass medians. The runs alternated which build went first. Lower times are better.

| Workload | Before (ms) | After (ms) | Speedup |
| --- | ---: | ---: | ---: |
| Load the folder | 47.096 | 38.731 | 1.22× |
| Sort by size | 2.222 | 0.211 | 10.53× |
| Sort by kind | 8.126 | 0.415 | 19.58× |
| Filter by `1`, `12`, `123`, then clear in Kind order | 16.412 | 0.912 | 18.00× |
| Return to name order | 0.235 | 0.016 | 14.69× |
| Complete `Rep` in the path field | 15.296 | 15.575 | 0.98× |
| Fuzzy find `r123` with ignore rules | 1,488.965 | 12.853 | 115.85× |
| Calculate folder size | 98.334 | 25.886 | 3.80× |

The largest improvement was for a selective query over simple ignore rules. Searching a directory with no rules or with complex patterns can give a much smaller gain. Path completion is an unchanged control. The small difference there is within the variation across runs. Directory loads still need a complete filesystem scan.

The [benchmark](../browse/main.blood) times loading through the worker and installing the listing, changing column sorts, typing and clearing a filter, and waiting for worker replies. It excludes fixture creation, window startup, AppKit polling, drawing and image decoding. The timings describe warm caches on this Mac. Storage, filename distribution, query selectivity and ignore patterns affect the results. They do not predict a single speedup for the whole app.

## How it works

* Haven records the boundary between navigable folders and files when it sorts a snapshot by natural name. It can return that order directly, sort numeric keys stably within each group, or sort the distinct Kind labels and keep the rows in each label in natural order. Other sort combinations still use the general comparator.
* As a filter narrows, Haven checks only the remaining rows. Clearing it restores the saved row IDs. Reloading, changing the sort or reordering after a metadata update discards those IDs.
* Fuzzy search checks directory exclusions before descending. For files it skips ignore checks when the query or score already rules out a match. Literal and suffix patterns use direct comparisons. More complex patterns still use Darwin’s `fnmatch`.
* Folder sizes use `getattrlistbulk` to read file types and data lengths in batches. If a directory returns incomplete metadata, Haven discards that directory’s partial count and queued children, then retries with `fstatat`. Both paths count hidden files and skip symbolic links.

## Repeating the comparison

Use separate checkouts with the same compiler and pinned Hemlock packages. To benchmark path completion, copy `browse/main.blood` from this revision into a checkout of `49e14da`. For the earlier comparison, copy the `browse/` directory, `workspace.blood` and `scripts/browse-bench.sh` from `49e14da` into a checkout of `9027e8c`. Run `scripts/browse-bench.sh` in each checkout. For repeats the compiled program is `target/browse-benchmark`. Run one program at a time and alternate which checkout goes first. The separate `scripts/blood.sh run --release haven_file_perf.main` benchmark covers natural sorting, projection, modification time sorting and syntax highlighting.
