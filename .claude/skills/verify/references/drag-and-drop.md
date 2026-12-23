# Drag and drop

Hemlock Native handles AppKit file URLs, source permissions, live modifiers
and native sessions in `native/drops.blood`. Haven starts `drag_files` after
a file drag passes the movement threshold. Incoming event 101 goes through
the Hemlock hit tree and `Workspace.destination` in `app/input.blood`.
The worker applies transfer checks in `files/operations.blood`.

## Automated checks

Run `scripts/blood.sh test`. Native tests cover operation masks.
`app/interaction_tests.blood` checks duplicate pins and copying into a
rendered folder row. `app/async_tests.blood` covers sidebar destinations,
invalid batches containing their destination and rejection in Settings.
These tests inject events. Real pointer feedback and Finder handoff need
the interactive pass below.

## Disposable fixtures

```bash
SRC=$(mktemp -d /tmp/haven-dnd-src.XXXXXX)
DST=$(mktemp -d /tmp/haven-dnd-dst.XXXXXX)
mkdir -p "$DST/inbox"
for f in one two three; do echo "$f" > "$SRC/$f.txt"; done
open -g "$SRC"
```

Launch isolated Haven on `$DST` using [the verification guide](../SKILL.md).
Only take control when the screen is free. Use fresh copies of the fixtures
for each case and keep every destination inside scratch storage.

## Manual incoming drops

Drag one file and then two files from Finder. Check destination highlighting,
the copy badge, the actual source and destination contents and refresh
without ⌘R.

| Target | Expected result |
|---|---|
| List or column background | Transfer into the current scratch folder |
| Folder row in List or Columns, or tile in Grid | Transfer into that folder |
| Scratch sidebar pin, tab or path crumb | Transfer into the displayed folder |
| Empty pin area in the sidebar or on Home | Add the item once, leaving the source intact |
| Settings, open dialog or menu | Ignore the drop |

Verify moves within a volume, copies across two disposable volumes and
copies when ⌥ is pressed during the drag. Repeat with a source that allows
only copying. Reject self-drops, descendants and invalid batches without
partially moving the source set.

## Manual outgoing drops

1. Drag from Haven to the scratch Finder window. Check native file icons,
   a multi-selection and the final file locations. Avoid the owner's Desktop.
2. Drag back into Haven and drop onto a folder. Then cancel with Esc or by
   releasing over an invalid target. No files should move on cancellation.
3. Sidebar pin drags must never start an outgoing file transfer.
4. After each drop or cancellation check that selection, hover and clicks
   still work. Inspect `ps -o %cpu= -p "$PID"` after a few idle seconds.
   Report sustained CPU activity, repeated drag events or crashes. For
   lifetime checks launch a separate isolated copy with
   `--env NSZombieEnabled=YES` and inspect its diagnostics.
