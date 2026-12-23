# Haven — agent guide

Haven is a macOS file manager written in Blood using [Hemlock](https://github.com/lpturmel/hemlock). It is meant to replace Finder.
The design plan lives in `docs/PLAN.md`.

## Autonomy
Agents working on this repo are autonomous and **do not need the owner's approval** to proceed. That covers:
- picking up and fixing bugs;
- branching and committing;
- pushing;
- opening, validating and merging PRs;
- starting validation sessions.

Don't stop to ask "should I continue?" or "ok to merge?". Decide, act, and report what you did. The guardrails that still apply are the workflow below (every PR passes the 3-tier validation before merging) and these limits:
- never force-push `main`;
- never touch files outside the repo and scratch folders under `/tmp`;
- never change system settings such as the default file viewer on the owner's machine.

## Layout
- `files/` owns directory snapshots, projections, background jobs, file operations, tags, highlighting and persisted state. Keep this package independent of rendering.
- `plans/` contains display-independent view geometry.
- `app/` owns workspace state, command dispatch, rendering and window lifetimes.
- `hemlock.rev` pins the shared library. `scripts/deps.sh` materializes its three Blood packages under `target/hemlock`. Change the library in its own repository, then bump the pin.
- `scripts/bundle-macos.sh`: builds `target/bundle/Haven.app`.
- `scripts/visual-check.sh`: bundles, launches and screenshots the app per view and per scenario in `scripts/visual-scenarios/*.json` (format in `scripts/visual-scenario.py`), and checks sidebar legibility (tier 3). A UI change adds a scenario for what it changes, so later runs keep capturing it.
- `factory/`: the software factory (`/factory`). For jobs on the `ui` surface its gate runs `factory/visual.sh` (the visual check on the job's branch) and the ui-reviewer judges the captures.
- `scripts/hemlock-compare.swift` compares two signed builds using isolated data and unmasked window captures.
- `.claude/skills/verify`: the `/verify` skill. It covers 3-tier validation plus per-feature runbooks (eject, drag and drop, settings, fonts, hover and layout).

## Rules
- Never do filesystem work on the UI thread. Queue it via `haven_files.Jobs` or the Hemlock image cache. Check generations before applying background results.
- Virtualize long lists with `hemlock.visible_rows`.
- Run `factory/checks.sh` before committing. It checks, lints, tests and builds the release with Blood.
- Measure listing, projection and highlighting budgets with `scripts/blood.sh run --release haven_file_perf.main`.
- To take screenshots, bundle the app first (`PROFILE=debug scripts/bundle-macos.sh`, then `open target/bundle/Haven.app`). The bundle id is `dev.haven.app`. The bare binary does not appear in the app list that screenshot tools use.
- Every build shares the bundle id, and the owner may have an installed copy running from `/Applications`. Never quit by bundle id (`quit app id "dev.haven.app"`), because that hits whichever instance came first. Stop your own instance by pid. `scripts/visual-check.sh` handles this already: it finds, captures and quits its instance by this checkout's bundle path and pid, so it runs fine next to other Havens. Screen-control tools (computer-use) are different: they also attach to the first `dev.haven.app` instance, which may be the owner's copy or a stale build. Before driving the app by hand, check `pgrep -fl MacOS/haven` and confirm which window you are acting on. Launch with `open -n --env HAVEN_STATE_DIR=$(mktemp -d) target/bundle/Haven.app --args <folder>` so the validation never touches the real state in `~/Library/Application Support/Haven`.
- Dev env vars: `HAVEN_STATE_DIR` (isolated state), `HAVEN_DISPLAY=<n>` (open on the n-th display, e.g. a secondary screen while the main one is busy), `HAVEN_WINDOW_SIZE=<w>x<h>` (initial size, e.g. `900x560` for the narrow List view), `HAVEN_FONT_SMOOTHING=0|1` (overrides Settings, for before/after captures), and `HAVEN_OPEN_SETTINGS=1` (opens the Settings window at launch, on the `HAVEN_DISPLAY` screen, so it can be captured without keystrokes), `HAVEN_HIDE_SIDEBAR=1` (opens the window with the sidebar hidden, as after View ▸ Toggle Sidebar), and `HAVEN_CAPTURE=1` (unattended captures: the app never activates itself, and its window floats above other apps on every Space without taking focus or clicks; `scripts/visual-check.sh` sets it with `VISUAL_WINDOW_ONLY=1`). Add `open -g` so a validation launch doesn't steal focus from whatever the owner is doing.
- `the Eject job` must only ever receive a real mount point: `diskutil` resolves any path to the whole disk that holds it.
- Hemlock Native handles the drag source and receives file URLs. Route drops through the same destination and operation checks as menu and keyboard commands.
- Preserve the native sidebar material behind the translucent layer and keep the main card opaque.

## Workflow: PRs and 3-tier validation
1. Work on a feature branch and open a PR against `main`.
2. **After creating a PR, start a fresh session (with no context from the authoring session) to validate the feature.** The validator follows the `/verify` skill (`.claude/skills/verify/SKILL.md`), runs all three tiers and posts the results as a PR comment. When a PR bundles several features, start one validation session per feature so each gets an unanchored look:
   1. **Unit tests:** `scripts/blood.sh test`. The PR must add or extend tests for the logic it changes, mostly in `files/`.
   2. **Integration tests:** Haven view tests using Hemlock elements and event injection for the view state it touches (navigation, selection, path bar, and so on), plus `scripts/bundle-macos.sh`.
   3. **Visual validation:**
      - Run `scripts/visual-check.sh`. It must exit 0. Other running Havens don't need to be quit. It captures `target/visual/{start,list,grid,columns}.png` composited over the real desktop, plus one capture per scenario file and a `.window.png` of each window alone. It fails if the sidebar is too bright for its text. If another app covers Haven during a capture, the composite is skipped rather than recording someone else's screen. Look at every capture, and never publish one that shows other apps.
      - Then drive the app by hand (keyboard input needs Haven to be the key window, so a screen-control agent needs full-screen control) through the feature and this regression checklist:
        - The sidebar is frosted: windows behind it are blurred, never readable. Its text is legible over a bright wallpaper. The content card is opaque and rounded, and the traffic lights don't overlap content.
        - List view: Date, Size and Kind sit under their headers on every row, and rows span the full width (Columns view too).
        - Path bar (⌘L): the completion dropdown paints above the page. Tab completes a unique prefix match. Enter navigates. A bad path shows an error.
        - Right-click and Ctrl-click open the context menu in the first tab (not only in ⌘T tabs). Esc closes it.
        - After switching to another app and back, shortcuts (⌘K, ⌘L) still work without clicking first.
        - Folders refresh live in every tab when files change on disk.
        - ⇧⌘N and rename select the renamed item. ⌘⌫ then ⌘Z restores it.
        - Drives: the eject button, the right-click "Eject" and ⌘E all eject a mounted disk image, and tabs on it go to the start page. A busy volume shows "in use by another app".
        - Haven ▸ Settings… (⌘,) opens one Settings window. Its switches take effect live (hidden files, preview, font smoothing).
        - Files drag in from Finder (list, grid, columns, sidebar, tabs, path bar) and drag out to Finder or the Desktop.
        - List view at 900×560 (`HAVEN_WINDOW_SIZE`): names stay readable and the optional columns drop out.
      - Describe each screenshot in the PR comment.
3. Fix whatever the validator finds on the same branch. Re-validate if the fixes are substantive.
4. Agents may **create and merge PRs on their own** once all three tiers pass and CI (if any) is green. Squash-merge, then delete the branch.

Factory jobs (`/factory`) run this validation inside the pipeline instead of in a separate session. The gate's `checks.sh` is tiers 1 and 2. For `ui` jobs, the gate's visual step (`scripts/visual-check.sh` on the branch, with the scenarios the job adds) and the ui-reviewer's look at every capture are tier 3. The hand-driven checklist is not a merge requirement for factory jobs; what a screenshot can't show is covered by view tests.
