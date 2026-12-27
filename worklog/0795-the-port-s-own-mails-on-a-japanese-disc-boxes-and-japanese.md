---
number: 795
title: The port's own mails on a Japanese disc: boxes, and Japanese words for them
date: 2026-12-26
area: ui, content
files: crates/piney-desktop/src/content.rs, crates/piney-desktop/src/app/mail.rs, crates/piney-rules/src/bundled/old_worlds.rs, crates/piney-rules/src/bundled/unlisted_areas.rs, crates/piney-game/src/mode/desktop.rs
started: 2026-12-26T16:29:17-07:00
took: 13m
---

# 795. The port's own mails on a Japanese disc: boxes, and Japanese words for them

Helba's mail (Old Worlds, on by default) was delivered on a Japanese disc as it is
on an American one: in ASCII. A Japanese disc's font has no ASCII, only the
keyboard's letters in full width, and draws a box for each letter it lacks. So the
mail was nothing but boxes there, title and sender too (pictured once with the old
code), since Japanese discs could be played. The mail of
Unlisted areas (791) had the same fault before it was ever released. Both are the
port's own words, no player's report led here: the notes of [[794]] showed the
boxes in a picture, and the mails were the other place that wrote ASCII.

## What a mail is now

- `content::port_mail` takes the volume and writes a rule's title, sender and lines
  with `kanji::written::own_words`, as the notes do: full width on a Japanese disc,
  untouched on an American one.
- A line of Japan's mails is 20 characters across, all of one width; America's
  narrow letters give about twice that. A rule's lines longer than 20 are broken at
  a space on a Japanese disc, so a mod's mail in English can be read there without
  a second version. Colour codes count nothing, as `str_len` measures.
- The two bundled mails have Japanese lines of their own, laid out for 20
  characters, titled "古い世界" and "語られぬエリア", from "ヘルバ" as the games
  write that name.

A save made before keeps its mail's English text, as the text is in the save. It is
drawn in full width now.

## Checked

`content::tests::the_ports_mails_suit_the_disc` holds the Japanese lines to the
font's letters and to 20 characters, and
`a_mail_in_english_is_broken_for_japans_letters` the breaking, with the same line
unchanged on America's disc. `mode::desktop::tests::port_mail_shots` (ignored)
pictures both mails in the mailer of Japan's Infection: every letter is there, the
yellow words are yellow, and no line reaches the scroll bar.

**Still unknown:** how the two mails read to a native reader
