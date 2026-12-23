#!/usr/bin/env bash
# Non-interactive unit, integration, lint and release gates.
set -euo pipefail
scripts/blood.sh check
scripts/blood.sh lint
scripts/blood.sh test
scripts/blood.sh build haven.main --release --opt z --lto full -o target/haven-release
