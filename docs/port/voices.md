---
title: Voices for lines that have none
status: solid
volumes: all
covers: piney_data::words (line_sum, on_the_disc, Words::meant), piney_game::mode::heard, piney_game::extra::lines (--export-lines), piney_desktop::event::message::Said, the hook LineSaid, piney_rules::sound::Sound::voice, piney_sound::brought (Order::Voice, Order::Quiet, Voice), Recordings::line
worklog: 824
---

# Voices for lines that have none

Not the game's. The story's lines are spoken; most of what the townspeople say is not, nor
what the party writes over their heads. A [mod](mods.md) can bring a recording for any of it,
which is heard as the line comes up. No script is needed.

## A first one

1. Get the list of what is said:

   ```
   piney-apples --start 1 -- --export-lines my-lines
   ```

   writes a table for each part you have built, `infection.csv` and so on, and ends;
   `piney-game --iso infection.iso --export-lines my-lines` does one disc's. Any
   spreadsheet opens it. One that is there already is left as it is, so notes you make in it
   are safe.
2. Find the line, say it into a microphone, and save it under the name the table has for it
   in its first column, with the ending of its kind: `Weapon Shop.1a2b3c4d.ogg`.
3. Put it into the folder `sounds` of a mod, as [sounds.md](sounds.md#a-first-one) has it.
4. Start the game again and go and hear it.

What a recording may be is in [sounds.md](sounds.md#what-a-recording-may-be); one that has
silence at its ends is best cut. **Settings**, **Sounds of mods** switches them off with the
rest.

## The table

| column | what |
| --- | --- |
| `recording` | what a recording of the line by this speaker is called |
| `whoever says it` | what one is called that is for everybody who says these words |
| `speaker` | who says it, as the window names them; nothing where that is anybody. `#0` is the player's character |
| `line` | the words, without their colours. `#0` is the player's name, `#1` that of whom it is about, `#a` and `#b` an element or an item, `%` and a letter a button |
| `the game's voice` | `yes` where the game has one. For another there, [sounds.md](sounds.md) |
| `where` | its place, as [translations](text.md) name it |

The eight digits count, as with the other recordings: `1a2b3c4d.ogg` does as well. One for the
speaker goes before one for whoever says it. So a line that fifty people share can have one
voice, or fifty, or one and another for a friend of yours.

A line is the same on every part that has it word for word, and a recording serves them all.
Where a [translation](text.md) has it in other words the recording goes by what is on the disc:
a mod of German voices works with a mod of German texts and without. Names that the game puts
into a line, in the party's balloons, do not matter: `Thanks #1!` is one line, whoever is
thanked.

The table has the scripts' lines, the party's, those of the people in the towns and the
balloons. What the game puts together as it goes is not in it: a trade a PC offers, with its
items and numbers, a Grunty race's results, Kite's calls to the party. Those can be had from
the log, as can anything else: start the game with
`PINEY_LOG=info,piney_game::mode::heard=debug` and it names each line as it is said, for the
speaker and for whoever says it. The disc also has lines that nobody comes to say; they are
in the table too.

## When it is heard

A line is said when a window of speech opens or goes on to it, or when a balloon opens. Help
texts and the windows that tell of an item or an area are not said.

- **In the window** there is one voice at a time. It ends as the window goes on or closes, as
  the game's voices do. The window waits for the button, not for the voice.
- **A balloon's** comes from the one it is over: from that side, softer from further away,
  gone at 3,000. It plays to its end, and several may at once.

Both are as loud as the player has the voices. Where the game has a voice for a line it is the
game's that is heard, and a recording by the line's name does nothing: that voice has a name
of its own ([sounds.md](sounds.md#what-a-recording-is-called)).

## From a script

`line_said` is raised for each line, also for those with a voice:

```lua
function line_said(e)
    if e.speaker == "Weapon Shop" and not e.voiced then
        play_sound({ sound = "grumble", voice = true })
    end
end
```

| `e` | what |
| --- | --- |
| `speaker` | the name over it, nothing where nobody is named; `#0` for the player's character |
| `text` | the words as they are shown, in the player's language, `\n` between the lines |
| `line` | the eight digits for this speaker, the same in every language |
| `voiced` | whether the game has a voice for it |
| `balloon` | whether it is over a head |

`voice = true` has a sound of [play_sound](music.md#sounds) be as loud as the player has the
voices, not the effects. Without an `at` it is the voice of who speaks in the window: it takes
the place of a recording by the line's name, and ends as the window goes on. `line` is also a
name to play a recording by, `play_sound({ sound = e.line, voice = true })`.

## In the port

`MsgWindow` keeps who began to say what (`take_said`), a balloon its own
(`ChatMsg::take_said`), and `mode::heard` tells the rules and orders the recording. Whether the
game has a voice is asked of the same tables as the sound driver asks
(`piney_data::sound::voice`, `Voice::pick`), for the voice the window has just asked for. The
name is the CRC-32 of the speaker, a line feed and the text, or of the text alone, in UTF-8, as
the disc has them: `Words::meant` goes back from a translation's words to the game's, and a
member's balloon brings its table's row along (`Ai::chat_row`), before the names are in it.
The order goes out whether or not a mod has a recording, and `piney_sound::brought` looks for
it, so nothing the game does depends on what the player has installed.

`--export-lines` finds the speakers by the way the talk pages find the words: from each
townsman's row of `npcTbl` through the pointer tables to the records
([talk pages](../engine/field-ui.md)).

`crates/piney-sound-classic/tests/brought.rs` holds the sound of it, `session/tests/voices.rs`
a shopkeeper, a passer-by and the party, and that what they say is in the table by the name it
is asked for.
