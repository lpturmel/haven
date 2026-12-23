# Drive eject

## Safety and automated coverage

Run `scripts/blood.sh test`. In `files/platform.blood`, the mount guard test
rejects root, parent traversal and bogus paths and checks APFS physical
store parsing. It never ejects a volume.

Review `eject` before any manual exercise. A child path passed to
`diskutil eject` can target its enclosing disk. Require an exact normalized
mount under `/Volumes/`, a match in the current ejectable volume list and a
second mount check after the disk queries. The fallback is unmounting just
the requested volume. Verify the startup disk, non-ejectable internal disks,
network mounts, unknown physical stores and shared disks take this path.
Only a distinct identified disk with no affected siblings can be ejected
as a whole.

## Manual test with a disposable image

Use only a scratch image you created for this run. Choose a unique name and
confirm its exact mount and backing image in `hdiutil info` before testing.
Never target a physical drive, the startup volume or an existing mount.

```bash
D=$(mktemp -d /tmp/haven-eject.XXXXXX)
NAME="HavenTest-$$"
MOUNT="/Volumes/$NAME"
hdiutil create -size 64m -fs APFS -volname "$NAME" "$D/test.dmg"
hdiutil attach "$D/test.dmg"
hdiutil info
```

1. Launch the isolated release. Check the sidebar and Start card for the
   eject control. Verify that the startup disk has none. Check tooltips,
   progress feedback and repeated clicks during eject.
2. Open tabs at the mount and a subfolder, plus one unrelated tab. Use the
   sidebar button. Verify removal with `hdiutil info`, refresh within the
   five-second polling interval and return of only affected tabs to Home.
   Check `app/main.blood` for the `.Ejected` reply handling.
3. Reattach and verify the mount before each repeat. Try the Start card,
   the drive row's context menu, File ▸ Eject and ⌘E from inside the volume.
   Try ⌘E outside it and verify no unrelated disk is touched.
4. For the busy case, hold a scratch file open in a separate terminal with
   `touch "$MOUNT/busy.txt"` and `sleep 600 < "$MOUNT/busy.txt"` using
   the verified mount. Look for “in use by another app”, confirm the drive
   remains listed, interrupt that sleep and retry.
5. On a known disposable multi-volume image, verify ejecting one volume
   leaves its sibling mounted and its tabs intact, including when a file on
   the sibling is busy. Report misleading whole-disk removal messages.
6. Detach only your remaining verified test mount with
   `hdiutil detach "$MOUNT"`. Once detached, remove the scratch image and
   its temporary directory.

A before/after window capture around a manual attach and detach checks
refresh only. Report any unexercised eject path as pending.
