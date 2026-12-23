# Hover, spacing and List columns

## Automated checks

Run `scripts/blood.sh test`. The tests in `plans/panels.blood` cover
column thresholds, preview layout, grid insets and partial rows.
`plans/chrome.blood` covers overflowing tabs and breadcrumbs. Offscreen
input tests verify routing and selection. Hover feedback, alignment and
clipping still need real captures and pointer movement.

## Layout review

Compare `app/chrome.blood`, `app/views.blood` and `app/overlays.blood`
with the release captures. Check whole-point font sizes, alignment and
ellipsis on long labels. Measure in points and scale by the display factor.

| Surface | What to inspect |
|---|---|
| Sidebar | 28-point rows, 6-point corners, consistent text origin for icons and tag dots |
| List | 26-point rows, 6-point corners, icons aligned under Name |
| Columns | 24-point rows with an even inset on both sides |
| Inline eject buttons | 20×20 targets with 4-point corners |
| Palette, fuzzy, tags, toolbar, tabs and completions | Consistent padding and hover feedback |
| Context menus | Legible highlight, aligned headers and separators, selected tag rings preserved |

Check `Surface.button` and the order of panel draws. Selected and active
fills must survive hover. Disabled controls keep the default cursor without
a hover fill. Borders and cursor rings must never shift layout. Hidden-item
dimming should leave hover and selection fills unchanged.

Grid names use `wrap` in `app/views.blood`. Check one- and two-line labels,
long words, tags, Unicode and an ellipsis without a leading space or overflow.

## Manual walk

1. Launch with `HAVEN_WINDOW_SIZE=900x560` and preview visible.
   `haven_views.list_layout` reserves 180 points for Name and drops Kind,
   Date Modified and then Size as space runs out. Expect Name and Size at
   the narrow preset. Widen to 1240×780, then toggle preview with ⌥⌘P.
   Check Date, Size and Kind under their headers on every row.
2. Move down the sidebar. Compare row heights, corners and label positions.
   Check unpin and eject affordances, hover regions and tooltips. Eject
   controls should only appear for eligible drives.
3. Walk List, Grid and Columns including selected and hidden items. Scroll
   under the pointer. Look for stale hover, mismatched row width, stacked
   fills and one-pixel shifts.
4. Repeat over toolbar segments, tabs, breadcrumbs, menus and palette rows.
   Capture the test window by ID and compare crops at 3× nearest-neighbour
   zoom. Follow [the screen and privacy rules](../SKILL.md).
