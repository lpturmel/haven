#!/usr/bin/env bash
# Match the release app's optimization flags. Use a fresh temporary project.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/blood.sh build haven_browse_perf.main --release --opt z --lto full -o target/browse-benchmark
exec target/browse-benchmark
