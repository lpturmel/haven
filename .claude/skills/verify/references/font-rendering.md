# Text sharpness and font smoothing

Haven sets `Canvas.smoothing` for each window in `app/main.blood`.
Hemlock Ink owns CoreText shaping, truncation and coverage in
`ink/text.blood`, `ink/glyph.blood` and `ink/gpu_text.blood` at the revision pinned by
`hemlock.rev`. Check that UI font sizes remain whole points at 1×.
Fractional positions can be necessary for accurate baselines.

## Automated checks

Run `scripts/blood.sh test`. The offscreen Ink tests exercise measurement,
painting, clipping and truncation. Haven's Settings test checks the flag
and dirty state. Neither establishes display sharpness or live repainting.

Run `scripts/metal-bench.sh` on Apple silicon for the complete CPU and Metal comparison. The shader samples glyph masks from a reusable atlas. Inspect the 2× cases and the odd-size, unsmoothed `metal-partial-tiles` visual scenario.

## Compare two releases

Use `scripts/bundle-macos.sh` in each checkout. For a baseline bundle
at `$BASELINE`, run the following from the candidate checkout using the
screen precautions in [the verification guide](../SKILL.md).

```bash
swiftc -O scripts/hemlock-compare.swift -o target/hemlock-compare
target/hemlock-compare "$BASELINE" target/bundle/Haven.app \
  --out target/parity --paired-captures --settle-ms 1700
```

Inspect both images and `report.json` for each view. The comparison
includes alpha and live free-space labels. Report nonzero differences,
including dynamic content, and rerun unexplained variations.

## Manual display checks

1. Use an isolated fixture containing long names, accented text and emoji.
   On a 1× display, launch the same release twice, once per setting,
   recording each PID and capturing its window before closing it.
   Use the launch command in [the verification guide](../SKILL.md) with
   `--env HAVEN_FONT_SMOOTHING=1` and then `--env HAVEN_FONT_SMOOTHING=0`.
   Confirm the capture's pixel dimensions equal the window's point size.
2. Compare the same unselected filename crop at native size and 3× nearest
   neighbour. Check stem contrast, clipped edges, ellipsis placement,
   coloured emoji, accents, tags and selection text. For a quantitative
   check, sum green-channel coverage between the card background
   `#1c1c1f` and text `#ececf1`. Smoothing should add weight without blur.
3. With the display free, toggle Font smoothing in Settings. Both windows
   should repaint immediately. Toggle back and compare against the captures.
4. Repeat on a 2× display, verifying twice the pixels per point. Look for
   excessive weight or smearing. Record unavailable display scales as pending.
