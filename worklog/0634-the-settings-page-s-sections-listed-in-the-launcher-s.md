---
number: 634
title: The Settings page's sections listed in the launcher's column: a jump to each, the one being read marked
date: 2026-12-04
area: ui
files: crates/piney-launcher/src/app/settings_page.rs, crates/piney-launcher/src/app.rs, docs/port/launcher.md
started: 2026-12-04T19:53:38-07:00
took: 16m
---

# 634. The Settings page's sections listed in the launcher's column: a jump to each, the one being read marked

The Settings page had grown long: seven sections and some sixty rows. Now, while it is the page, the launcher's column lists its sections under Settings, smaller and set in. A click on one, or right or A on it with a pad or the keys, puts that section's heading at the top of the page and the focus on its first row. As the page scrolls, the section being read is marked in the accent colour. Reference: [the launcher's Settings](../docs/port/launcher.md#settings).

## How it is put together

- **One list.** `settings_page::Group::all()` is `Section::ALL` (the game's table) followed by Saves and Updates. The page is built from it (`settings_blocks`) and so is the column (`section_links`), so a section added to the table shows up in both.
- **The jump.** `jump_to` reads where the heading was laid out in the last frame (`ScrollHandle::bounds_for_item`; the page's first child is its title). It sets the page's scroll to `jump_offset(head, top, max)`: the heading at the view's top, held within how far the page can scroll. The focus then goes to the section's first row that takes it (`section_first`), not its Reset. The offset is set directly rather than through `scroll_to_top_of_item`, so the jump knows at once where it left the page.
- **The mark.** `marked_section` takes each heading's top on screen from the last frame's layout and the scroll, and `section_at` picks the section: the last whose heading has reached the top (within 1px), or Display while none has. Gameplay, Saves and Updates are short and come last, so their headings cannot reach the top; a jump to one of them is remembered with the offset it set. That section stays marked while the page is still at that offset and its heading is on screen, and once the page moves the plain rule takes over. GPUI re-renders the view when the wheel moves the page, so the mark follows the wheel. A pad or key step's `scroll_to_item` only takes effect in the next frame's prepaint, after the render that asked for it. So the step asks for one more render two frames later (`on_next_frame` inside `on_next_frame`; the first runs before the frame that scrolls).
- **The column.** `Focus::Section(Group)` is a new place for the focus. From Settings, down goes into the sections, down from the last goes on to Logs and help, up from the first goes back to Settings, and B goes back to the column. Right or A jumps. The pages and sections sit in one list that scrolls (`side_scroll`) when the window is too short, with the pad's hints, the GitHub link and the version below it, so they are never pushed off. The list is scrolled to keep the focused entry in view. The spacing is unchanged: the column's 8px gap became the same margins, so the list can scroll.

## Seen

In a nested `kwin_wayland --virtual` with its own Xwayland (never the desktop in use):

![Settings at the top: the sections under Settings, Display marked](0634-the-settings-page-s-sections-listed-in-the-launcher-s/sidebar-settings-top.png)

A jump with the keys (Escape, down four times, Enter): the Keyboard heading at the top, the focus on D-pad up.

![After jumping to Keyboard with the keys](0634-the-settings-page-s-sections-listed-in-the-launcher-s/sidebar-keys-keyboard.png)

Twenty-one wheel steps down: the mark has moved to Controls.

![Mid-scroll in Controls](0634-the-settings-page-s-sections-listed-in-the-launcher-s/sidebar-scroll-controls.png)

At the window's minimum size (900x600), the focus on Updates: the list has scrolled, and GitHub and the version are still there.

![At the minimum height, the list scrolled to Updates](0634-the-settings-page-s-sections-listed-in-the-launcher-s/sidebar-min-height-keys.png)

Also checked: a click on Keyboard and one on Updates (Updates stays marked at the page's end), two steps up from Keyboard's first row (the mark moves to Controls once the page scrolls), and the column on another page (no sections). The harness's clicks were sent too fast for GPUI through Xwayland, a press and release with no time between, and did nothing. They are now a move, 0.4 s, a press, 0.1 s, a release. The README's two Settings pictures were taken again with the column.

Tests: `settings_page::tests::the_sections_in_page_order`, `a_jump_puts_the_heading_at_the_top`, `the_section_at_the_top_is_marked`, `a_jump_is_marked_while_its_heading_shows`. Launcher 55 passed; clippy (Linux and `x86_64-pc-windows-gnu`), fmt, deny ok.

**Still unknown:**
- how the column feels with a real pad: the jumps were driven with the keys, which go through the same `act` as the pad's buttons
