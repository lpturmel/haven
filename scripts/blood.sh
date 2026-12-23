#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/deps.sh
if [[ -n "${BLOOD:-}" ]]; then exec "$BLOOD" "$@"; fi
if command -v blood >/dev/null 2>&1; then exec blood "$@"; fi
exec "$HOME/.blood/bin/blood" "$@"
