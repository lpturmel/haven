---
name: verify
description: Validate a Haven change end to end with the 3-tier check from AGENTS.md (unit tests, Hemlock integration tests and a release build, then visual and interactive checks in the real app), and post the results on the PR. Use it for /verify, when validating a PR or branch, or when checking that a feature (drive eject, drag and drop, Settings, font rendering, hover and layout, list columns) works in the running app. Includes per-feature runbooks under references/.
---

# Verify a Haven change

Validate independently using the diff and the running app. Report what you saw,
including failures, with evidence (test output, screenshots, measurements).

## 0. Scope

1. Find the PR and the feature you were asked to check:
   `gh pr view <n> --json title,body,headRefName,files`, then `git diff main...HEAD`.
2. Pick the runbook(s) that apply:

   | Feature | Runbook |
   |---|---|
   | Drive eject | [references/eject.md](references/eject.md) |
   | Drag and drop in and out | [references/drag-and-drop.md](references/drag-and-drop.md) |
   | Settings window and menu bar | [references/settings.md](references/settings.md) |
   | Text sharpness, font smoothing, Hemlock Ink | [references/font-rendering.md](references/font-rendering.md) |
   | Hover states, spacing, alignment, List columns | [references/hover-and-layout.md](references/hover-and-layout.md) |

   Anything else gets the generic tier-3 checklist in AGENTS.md.

## Tier 1 · Blood unit tests

```bash
scripts/blood.sh test
```

All suites must pass. Check the PR adds or extends tests for the logic it
changes (mostly `files/`). A test that fails once and passes on rerun is
still a finding: name it in the report, and fix it if the PR touched it.

## Tier 2 · Integration and build

- Check `app/interaction_tests.blood` and `app/async_tests.blood` for coverage of changed interactions. These run offscreen with Hemlock events and isolated state. Record uncovered native interactions for tier 3.
- Run `factory/checks.sh` for Blood check, lint, workspace tests and a release executable. Its test step includes tier 1.
- Run `scripts/bundle-macos.sh` to build and verify the signed release. `scripts/deps.sh` prepares the Hemlock revision from `hemlock.rev` automatically.
- For performance changes record medians from `scripts/blood.sh run --release haven_file_perf.main`. Report timings separately from the test count.

## Tier 3 · The running app

### Ground rules (read before launching anything)

- **Don't disturb the owner.** Before any GUI step, check what's in front:
  `lsappinfo info -only name $(lsappinfo front)`. If it's a game, a video
  call or a full-screen app, the owner is busy. Don't take full-screen
  control, don't send keystrokes or clicks, and launch only with `open -g`
  (background). Do everything that works headlessly: window captures,
  scripts, tests. List the interactive checks as **pending: screen was in
  use** in your report rather than grabbing the mouse.
- **Never take a full-screen capture to publish.** It shows whatever the
  owner has open. Capture Haven's own window (`screencapture -l <wid>`).
- **Stale instances.** Every build shares bundle id `dev.haven.app`:
  `pgrep -fl MacOS/haven`. Don't kill instances you didn't start. Target
  yours by PID (the helper below) instead.
- **Isolated state.** Always `--env HAVEN_STATE_DIR=$(mktemp -d)`.
- **Scratch only.** Keep manual fixtures, disk images and captures in `/tmp`
  or your scratchpad. Leave generated reports in ignored build output or
  scratch space. Never commit captures or use the owner's folders.

### Launch and capture your own build

```bash
PROFILE=release scripts/bundle-macos.sh
FIX=$(mktemp -d /tmp/haven-verify.XXXXXX)
mkdir -p "$FIX/docs" "$FIX/src"
echo hi > "$FIX/a.txt"
STATE=$(mktemp -d /tmp/haven-state.XXXXXX)
open -g -n --env HAVEN_STATE_DIR="$STATE" --env HAVEN_DISPLAY=1 \
  target/bundle/Haven.app --args "$FIX"
sleep 4
PID=$(pgrep -n -f "$PWD/target/bundle/Haven.app/Contents/MacOS/haven")
read WID BOUNDS < <(swift scripts/haven-window.swift bounds "$PID")
screencapture -x -o -l "$WID" "$STATE/window.png"
```

Dev env vars:
- `HAVEN_DISPLAY=<n>`: open on display n (0-based). Use a screen the owner
  isn't using. A window hidden behind a full-screen app stops repainting, and
  its captures show a stale first frame (an endless "Loading…" is the tell).
- `HAVEN_WINDOW_SIZE=<w>x<h>`: initial size in points (minimum 900×560).
- `HAVEN_FONT_SMOOTHING=0|1`: overrides the Settings switch.
- `HAVEN_OPEN_SETTINGS=1`: opens Settings at launch (on the `HAVEN_DISPLAY`
  screen), for captures without sending ⌘, to a background window.

`scripts/visual-check.sh` (required, must exit 0) finds, captures and quits
its own instance by bundle path and PID, so it runs next to other Havens.
Stop only the PID you launched. Close your manual test instance before
running the script against the same checkout. Use `PROFILE=release scripts/visual-check.sh` when the screen is free.
Review every entry in `target/visual/captures.txt`. When the screen is busy,
use `VISUAL_WINDOW_ONLY=1 PROFILE=release scripts/visual-check.sh`. This
leaves focus alone and skips the composite sidebar luminance check. Record
that check as pending whenever the composite was skipped.

### Driving the app

Keyboard input only reaches Hemlock when Haven is the key window, which needs
full-screen control. Only do this when the screen is free (see the ground
rules), then release control as soon as you're done. Walk the feature's
runbook, then the regression checklist in AGENTS.md.

## 4. Report

Post one PR comment per validation session
(`gh pr comment <n> --body-file report.md`):

- **Verdict:** pass, fail, or pass with pending items.
- Tier 1 and tier 2 results (test counts, any flake).
- Tier 3: each check as pass, fail or pending, with what you saw. Describe
  each screenshot; attach only window captures.
- Bugs found: steps to reproduce, expected and actual behaviour.

Per AGENTS.md, bugs you find get fixed on the same branch (with tests), then
re-verified.
