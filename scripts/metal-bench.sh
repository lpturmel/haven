#!/usr/bin/env bash
# Offscreen only. The timed GPU path includes waiting for the command buffer.
set -euo pipefail
cd "$(dirname "$0")/.."
export BLOOD_NO_VERDICT_CACHE=1 HAVEN_METAL_BENCH=1
exec scripts/blood.sh test haven --release --show-output --timeout 180 -k "Metal frame parity"
