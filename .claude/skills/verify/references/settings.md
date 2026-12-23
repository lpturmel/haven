# Settings window and menu bar

The menu lives in `app/menus.blood`. `app/main.blood` owns both native
windows and periodically queues changed preferences for saving.
`app/pages.blood` draws the controls and `app/commands.blood` applies their
actions. See `files/state.blood` for the saved fields.

## Automated checks

Run `scripts/blood.sh test`. The Settings case in
`app/interaction_tests.blood` opens the offscreen page and checks hidden
file reload, preview, smoothing, independent scrolling, ⌘W and Esc.
`app/async_tests.blood` checks that Settings ignores filesystem drops.
State tests cover compatibility and protection against damaged or newer files.

## Manual checks

Use a fresh `HAVEN_STATE_DIR` and leave `HAVEN_CAPTURE` unset for
persistence testing. Never change the owner's default file viewer.

1. Check Haven ▸ Settings… and ⌘, above the default-viewer commands. Verify
   one fixed-size 560×560 window, unobstructed traffic lights and title.
   Invoke again from each window and check focus and duplicate prevention.
   Close with Esc and ⌘W, then reopen.
2. Try all three default views in folders without per-folder preferences.
   Check hidden items in multiple tabs and preview visibility live. Use
   an ignored fixture to test “Fuzzy find respects .gitignore”.
3. Toggle smoothing and inspect both windows using
   [the font checks](font-rendering.md). Step grid size by 8 points,
   check the 48 and 128 limits, tile layout and control state.
4. Scroll to Terminal app and Editor command. Check editing and persistence
   with harmless known values. Only exercise ⌥⌘T and ⌥⌘E on scratch files.
5. Verify the Make Default… confirmation and cancel it. Do not confirm
   either change or restore Finder on the owner's machine.
6. Check `$HAVEN_STATE_DIR/state.json` after the next save tick. Quit and
   relaunch using the same directory. Verify all choices persist and that
   closing the main window leaves no stray Settings window.
