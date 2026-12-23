#!/usr/bin/env bash
# Materialize only the three packages Haven imports, at the reviewed commit.
set -euo pipefail
cd "$(dirname "$0")/.."
rev="$(cat hemlock.rev)"
[[ "$rev" =~ ^[0-9a-f]{40}$ ]] || { echo "Invalid hemlock.rev" >&2; exit 1; }
if [[ -f target/hemlock/revision && "$(cat target/hemlock/revision)" == "$rev" ]] &&
    [[ -f target/hemlock/native/package.blood && -f target/hemlock/ink/package.blood && -f target/hemlock/core/package.blood ]]; then
    exit 0
fi
mkdir -p target
stage="$(mktemp -d target/hemlock-stage.XXXXXXXX)"
trap 'rm -rf "$stage"' EXIT
source="${HEMLOCK_REPO:-https://github.com/lpturmel/hemlock.git}"
if [[ -d "$source" ]]; then
    git -C "$source" cat-file -e "$rev^{commit}"
else
    git init -q --bare "$stage/git"
    git -C "$stage/git" fetch --quiet --depth=1 "$source" "$rev"
    source="$stage/git"
fi
mkdir -p "$stage/packages"
git -C "$source" archive "$rev" core ink native | tar -xf - -C "$stage/packages"
echo "$rev" > "$stage/packages/revision"
if [[ -e target/hemlock ]]; then mv target/hemlock "$stage/old"; fi
mv "$stage/packages" target/hemlock
