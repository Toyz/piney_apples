---
title: Buttons shown as a mod wants them
status: solid
volumes: all
covers: piney_rules::sign, the action ShowButton, Book::sign, piney_mods::signs, piney_desktop::draw::signs (Signs), piney_desktop::draw::own (button), piney_game::extra::hands
worklog: 823
---

# Buttons shown as a mod wants them

Not the game's. The game says which button does what with the pad's own signs: "△ button:
view status of armor", a circle before what can be examined, L1 and R1 at the sides of a
page. A [mod](mods.md) can have each of the eight shown as something else: the key the
player has for it, other words, or a picture.

```lua
-- The keys in the place of the buttons, while the keyboard is played with.
function draw(e)
    for _, button in { "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2" } do
        show_button(button, { key = true, with = "Keyboard" })
    end
end
```

The port brings no such mod: this one, in a folder with its `mod.toml`, is all there is to it.

`show_button(button, how)` can be called at any hook. It holds, wherever the game goes,
until the rule is switched off or a rule says otherwise; `show_button(button, {})` is the
game's own again. `draw` is the hook to do it at: it comes with every screen, the title and
the desktop too. A save state has what a mod asked for, not the player's keys.

| field | what |
| --- | --- |
| `key` | `true`: the key the player has for the button, as the [launcher's Keyboard page](controls.md) has it. With none there it is `text`, or the game's own sign |
| `text` | words, at any place where the button is shown. Short ones: there is little room |
| `picture` | in the windows a picture of the mod's own by its name, from [`textures/`](textures.md) as [`draw_picture`](screen.md#what-can-be-drawn) takes it. In the texts it is still the key or the words, and the game's sign without them |
| `w`, `h` | how large the picture is, 16 and 16 when left out, as the game's round buttons are; L1 to R2 are 32 and 16 |
| `with` | `"Keyboard"` or `"Pad"`: only while that is what the player uses, which is the one they last pressed something on |

**A script is not told the keys.** It asks for "the key" and the port fills it in. So a
[pad log](controls.md) played again on another machine, with other keys, does the same.

## Where it shows

- **In the texts**, the signs ○, △, □ and × become the words or the key's name: "S button:
  view status of armor". A text in the middle of its window is still in the middle. On
  America's discs that is every one of these signs. On Japan's only those with ボタン after
  them, since a riddle leaves out letters with ○ there, and × is "times".
- **In the windows**, the button's picture becomes the cap of a key with the words on it, or
  the mod's picture: the prompt over a person or a chest, the pages' L1 and R1, the Ryu
  Books, the shortcuts of [Quick slots](rules.md), and the name entry of Japan's discs. The
  edge of a cap lights up as the game's buttons swell.

Words the game writes out, as "START button" and "analog stick", are texts like any other
([text.md](text.md)). The Controller page has a picture of a whole pad, which a
[texture](textures.md) can replace. A picture of its own for every button at all times, with
no script, can be had with a texture too: they are in `TEX_xwindo00`.

## In the port

The rule's `Shown` is in the [book](rules.md), a button to an entry, and stays there from
place to place. The program tells the game the player's controls each frame
(`Mode::set_hands`, `piney_game::extra::hands`): the keys' names, and whether a pad or the
keyboard is played with. `Signs::of` puts the two together before the frame, in the disc's
letters, into `SaveState::signs`, which no state keeps.

`SaveState::names` hands them on with the player's names, which every text is drawn and
measured with: `Signs::told` changes the text before `ccKanji`'s own passes see it, and
with nothing asked for does not touch it. `disp_button` marks the packets it makes with
their button, and the frame's drawing (`piney_fieldui::render`) draws `own::button` in the
place of those.

`session/tests/own_signs.rs` holds it on four discs, `draw/signs.rs` what is a button in a
text and what is not.
