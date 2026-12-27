# Large folder performance

Run `scripts/browse-bench.sh` on macOS to measure Haven’s workspace and filesystem workers. It uses the same Blood flags as the bundled app (`--release --opt z --lto full`). It creates a temporary folder with 20,000 small files across eight extensions and a hidden `.gitignore`, warms up once, and reports medians over nine passes. Each pass checks the results, including the number of matching rows, excluded files and total bytes.

## Measurements

The starting point was [9027e8c](https://github.com/lpturmel/haven/commit/9027e8c). Both builds used Blood 0.0.22 on the same Apple silicon Mac running macOS 27. Each column gives the median of three independent nine-pass medians. The runs alternated which build went first. Lower times are better.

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

Use separate checkouts with the same compiler and pinned Hemlock packages. To benchmark `9027e8c`, copy the `browse/` directory, `workspace.blood` and `scripts/browse-bench.sh` from this revision into that checkout. Run `scripts/browse-bench.sh` in each checkout. For repeats the compiled program is `target/browse-benchmark`. Run one program at a time and alternate which checkout goes first. The separate `scripts/blood.sh run --release haven_file_perf.main` benchmark covers natural sorting, projection, modification time sorting and syntax highlighting.
