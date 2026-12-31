---
number: 890
title: The reply that brings the next mail has a colour
date: 2026-12-31
area: ui
files: crates/piney-rules/src/bundled/reply_hints.rs, crates/piney-rules/src/hook.rs, crates/piney-desktop/src/app/mail.rs, crates/piney-game/src/extra/answers.rs, crates/piney-game/src/session/tests/reply_hints.rs, docs/port/rules.md, docs/port/mods.md
started: 2026-12-31T00:46:31-07:00
took: 15m
---

# 890. The reply that brings the next mail has a colour

Issue 127 asks for the reply that goes on to have a colour, where a mail asks for one of two.

## What a reply does

The mailer writes 5 or 6 into the mail's byte of `mailList`, for the first and the second reply, and the
event scripts ask for it: `mail_5` and `mail_6`. Over all volumes a block that asks does three things and no
others: it sends mails, adds to the character's friendship, or closes the event, which ends that
character's mails (`end_event`). So what a reply does can be read off the disc, and no list was written.
`extra::answers` reads it once from the scripts the game has read anyway.

| goes on with | Infection, Mutation, Outbreak | Quarantine |
|---|---|---|
| the first reply alone | 90 | 113 |
| the second alone | 25 | 37 |
| both | 19 | 19 |
| neither | 10 | 10 |
| mails | 144 | 179 |

Of the 19 with both, some skip a mail and some give more friendship for one: 85 goes to 87 or to 86, both
with 10; 130 goes to 131 with nothing or to 132 with 10. The 10 with neither differ in friendship alone.
On Quarantine seven replies send the last mail and close the event at once. The next mail may also wait for a friendship that is not there yet, whichever reply it was.

## What the rules are told

A new hook, `ReplyNamed`, for each of the two replies while the mailer lists them (`ReplyList`): the mail,
which reply this is, and for both what comes of them, `{ mails, friendship, ends }`. A rule or a mod
answers with `Colour`, as for an item's name. A rule's own mail has nothing in it, since only the rule knows.

**Reply hints** is a bundled rule on it, off by default. The reply that alone goes on has the colour. Where
both do, or neither, it is the one with more friendship, or by its option both or neither. Where both are
alike in all, both have it: there is no wrong one. The colour is blue, green, gold, red or violet.

## Checked

- `the_scripts_say_what_a_reply_does`, on all eight discs: the number of mails, BlackRose's four of
  Infection, and that every mail sent is one of the disc's.
- `the_reply_that_goes_on_has_its_colour`: mail 86 opened on Infection, Quarantine and Japan's Vol. 1, which
  has a chooser of its own. Against the same frame without the rule only the letters of the second reply
  differ, and only in colour. A picture shows it blue and easy to read on the window.
- Two tests of the rule alone, and one of a mod in Lua and in Rhai on the same hook.

**Still unknown:** nothing.
