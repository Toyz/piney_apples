# Journal 1 for Steam Deck

This test adds a scrollable history to US Infection. Both launchers include Toyz main through [6fc8aeb](https://github.com/Toyz/piney_apples/commit/6fc8aeba592544a12afc4ba3d3e2b0e2a6f22ba6) and Ripple's visual experiments. [Setup and commands](START-HERE.txt) · [Linux kit](https://github.com/MisterCletus/piney_apples/tree/journal-1-linux)

## What to try

1. Run `bash PlayJournal.sh Wide` from the unpacked kit. Pass the three NPCs in Mac Anu, let several overhead bubbles disappear and start a conversation.
2. Hold **L3**, tap **D-pad Up** and release both. The journal should open at the newest line. Check whether a line held on screen appears once and whether a genuinely repeated line appears again. Check speaker names and line wrapping.
3. Use **Left/Right** to cycle All, Dialogue and Bubbles. **Up/Down** scroll by row and **LB/RB** turn pages. Gold indicates dialogue, mint indicates a bubble. The header counts wrapped rows in the current view. Release L3 before using the shoulders.
4. Close with **B**. Check that audio resumes and the conversation stays on the same line. Keyboard controls are F4, arrows, Page Up/Down, Home/End and Escape. F4 also closes the journal.
5. Repeat the tight dungeon turn if convenient. Double-tap fast-forward just after a hitch. If you notice a new issue, compare `bash PlayControl.sh Wide` on the same route. Control has the same renderer and no history.

## How it works

Toyz resolves speaker and text for the LineSaid event. The optional `--deck-journal` listener copies those lines during live game steps, before the script subscription check. It needs no script or OCR. A bubble that stays up for 60 frames should still create one entry. If the game sends two events, we keep both.

History holds the latest 512 nonempty events across area changes in this process. Time shows hours, minutes and seconds of simulated session time, including game menus and fast-forward. Reading pauses simulation and audio. Loading a save does not restore an earlier transcript. Exiting clears it. The US font preview simplifies punctuation and substitutes ? for unsupported characters. Missing speaker names show as Nearby or Dialogue. Only text sent through LineSaid is eligible. Mail, general menus, system notices and video subtitles have no separate capture path yet.

## Data and performance

First launch needs an earlier Deck test profile with a slot 1 card and your own prepared Infection data. The launcher prefers the Ripple card and copies settings and slot 1 once into `~/.local/share/piney-deck-clock/journal-profile` (or your XDG data directory). Both shortcuts subsequently use that copy. If needed, set PINEY_GAME_DIR to the folder with infection.disc and chunks.pak. A different builder may prepare a separate data cache. Allow enough disk space for a second copy.

Both launchers default to 3× with the same 60 Hz presentation target, texture budget, camera guards, dust, buffs, water, chest and portal handling. Remove Wide for 4:3. Add NoLog to skip performance capture. Journal still works. Otherwise the first 15 minutes from field entry are traced. Journal viewing has its own trace context. The journal adds no dialogue text to performance CSVs. Quit normally and share only results. Keep private logs and game data local.

The last Ripple Wide dungeon turn showed a sharp change in camera distance during contact with scenery. There were no missed normal-speed field slots in that window. Keep that camera path unchanged for this comparison. Next, check camera contact separately from room setup stalls, then assess missing message types and other languages after playtesting.
