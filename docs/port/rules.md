---
title: Rule hooks, the port's rules that may change play
status: solid
volumes: all
covers: piney_rules::happened, piney_rules (Rule, Manifest, Setting, Kind, Choice, Value, Config, Cx, Character, Stat, Others, register, replace, all, find), piney_rules::hook (Hook, HookKind, DungeonKey, Thing, Placed, Fresh, Statue, Object, DungeonEntered, StatueOpened, RoomLeft, DungeonLeft, FieldLeft, AreaNamed, ReplyNamed, SkillsListed, SkillPage, FluteBlown, SaddleButton, Sought, ItemShown, Chord, ButtonHeld, Button, Row, SignalSent, PartyOrder, Command, Member, StorageListed, ShopListed, Shop, Ware, TownsListed, MusicChosen, Music, ScreenDrawn, Seen, MenuOpened, MenuAnswered, FoesChosen, PortalOpened, AreaCleared, Holds, ItemSold, ItemUsed, Foe, FightBegan, FightEnded, BlowLanded, MemberFell, MemberRevived, FoeMet, FoeFelled, ProtectBroken, FoeDrained, ItemGot, ItemGiven, SkillLearned, LevelGained, StoryEnded, Source, GameStarted, DesktopEntered, MailSent, MailRead, MailReplied, Operate, Target, ObjectKind, Trap, Draw, Stage, ItemNamed, Item, Adds, Power, Wearer, MapDrawn, Map, Mark, Arrived, Place, AreaKey, Carried, InfectionMoved, InfectedBy, ExperienceGained, EarnedBy, ActionButton, Aim, WallMet), piney_rules::action (Action, Breakable, Order, Look, Drawn, Paint, Note, Way), piney_rules::screen, piney_rules::menu, piney_rules::put, piney_rules::book (Book, Deed, State, Json, Legacy), piney_rules::haven (Beside), piney_rules::mail (PORT_SLOTS, MailText, Reply, MailId, PortMail, deliver, mark_read), piney_rules::sidecar (Side, write, read, restamp, legacy), piney_rules::bundled (dungeons_remember, old_worlds, fortune_wire, glows_fade, upgrade_hints, portals_shown), Area::rules_operate (the Operate hook), Area::rules_map_drawn (the MapDrawn hook), AreaMode::rules_screen (the ScreenDrawn hook), Session::ask_looks (the Draw hook), piney_render::Looks, piney_render::Paint, piney_fieldui::names::Names (the ItemNamed hook), piney_fieldui::notes, piney_fieldui::menus::quick (UseSkill, and UseItem at a chord), AreaMode::rules_chords (the Chord and ButtonHeld hooks), piney_input::chord, MenuCtrl::use_instead and menus::target::use_instead (UseItem), piney_event::Host::rules, piney_world::rules, World::rules_entries and rules_leave, Combat::start_entries (the DungeonEntered hook), Mailer port mails and its MailRead and MailReplied hooks, content::port_mail, SaveSys read_rules, settings::RULE_ALIASES and store_rules, the launcher's Mods page, settings.toml rule. lines, the console's rule and rules, the pad log's rule lines
worklog: 658, 753, 761, 763, 765, 772, 773, 774, 778, 779, 780, 781, 782, 790, 791, 792, 793, 794, 796, 797, 798, 799, 800, 801, 802, 805, 842, 845, 846, 849, 850, 852, 853, 854, 857, 861, 862, 864, 865, 866, 867, 868, 880, 883, 889, 890
---

# Rule hooks

Not the game's. A **rule** is a piece of the port that may change play:
hooks at fixed points of the game hand it plain data, it answers with
actions, and the port keeps its state for it. `crates/piney-rules`. Twenty-three
rules are bundled: **Dungeons remember** ([no-cheese.md](no-cheese.md),
off by default), **Helba's mail** (Old Worlds, on by default),
**Fortune Wire at hand** (issue #86, off by default), **Glows fade in
fog** (issue #107, off by default), **Upgrade hints** (off by default),
**Portals shown** (a field's map shows its magic portals without a
Fairy's Orb, and by its option a dungeon's map those of the rooms not
entered yet; off by default), **Fairy's Orb on arrival** (issue #106:
an orb from the bag used on entering a field or a dungeon's floor; off by
default), **Infection limit** (issue #93: Data Drain never brings the
infection past 99 %, or a lower limit; off by default), **Keep attacking**
(issue #91: Kite's blows go on while the attack button is held, or from one
press to the next; off by default), **Experience**
(issue #96: a foe felled gives 200 % of the game's, or 0 to 1000; a cheat,
off by default), **Walk through walls** (issue #96: no wall stops Kite; a
cheat, off by default), **Kite's outfit** (issue #104: the green he begins
in or the red one, whatever the story says, in any colour; off by default),
**Cleared areas** (issue #95: the Chaos Gate shows an area in green once every
chest of its dungeon is opened and its boss beaten; off by default),
**Kite's later drains** (issue #87: Drain Arc, 2128 Drain and Drain Heart in
every volume, from the start or by the drains done; a cheat, off by default),
**Unlisted areas** (issue #87: a mail from Helba puts the areas the games
never give the words of on the Word List; off by default), **Later
Grunties** (issue #87: the flute asks which Grunty comes on the discs where one
comes at random, and Triangle in the saddle sends it to a food, the dungeon or a
portal on those before Outbreak; off by default), **Quiet finds** (issue #87:
what a chest, a pickup or a Data Drain gives, and by its option a scene, is told
by a line at the side of the screen and nothing stops; off by default),
**Quick slots** (issue #87: sixteen items, skills and orders to the party on a
face button with a shoulder button held; off by default), **More room at Elf's Haven** (issue
#92: 300 kinds of item kept there, or 150 to 950, not 99; off by default),
**Shops sell what you sold** (issue #92: what Kite sells to a shop can be bought
again, as many as he likes, for three times its price; a cheat, off by default),
**Take the lead** (issue #90: two buttons put the next of the party under the
pad, and Kite fights on his own, [party-lead.md](party-lead.md); off by default),
**Protect gauge** (issue #126: what is left of a foe's Protect as a bar over its
life bar, and how long a Protect Break lasts yet; off by default)
and **Reply hints** (issue #127: of a mail's two replies, the one that brings that
character's next mail has a colour; off by default).
Those are written in Rust. A player's own are scripts in a mods folder, on the same hooks:
[mods.md](mods.md). Views and state go in, state and actions come out,
and nothing is shared.

**With no rule on, the game is the PS2's.** A hook point first asks
whether any rule listens (`Book::listening`); with none it builds no
view and changes nothing, and no hook draws from any generator. The
tests check it frame for frame (Tests, below).

The crate is its own, not part of `piney-events`: those events are
observe-only ("listening never changes the game", docs/port/events.md),
and the launcher and the journal depend on that crate. Rules act, keep
saved state and need the save. What the events tell of reaches rules as hooks
too ([below](#the-hooks-the-events-make)).

## A rule

```rust
pub trait Rule: Sync + Send {
    fn manifest(&self) -> &'static Manifest;
    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action>;
    fn offers(&self) -> &[String]; // default: none
    fn answer(&self, cx: &Cx<'_>, name: &str, given: &serde_json::Value, state: &mut State)
        -> Result<(serde_json::Value, Vec<Action>), String>; // one of those, called by another rule
    fn migrate(&self, legacy: &Legacy, state: &mut State) -> Vec<Action>; // default: nothing
}
```

A rule keeps nothing between calls; everything it remembers is its
`State`. The **manifest** gives:

| field | what |
| --- | --- |
| `id` | the key of its state, its switch and its settings (`dungeons_remember`) |
| `name`, `about` | for the Settings page and the console's `rules` |
| `on_by_default` | its switch when the player has not set it |
| `cheat` | whether it makes the game easier than it was made to be. Nothing in the port treats such a rule another way; the Mods page has them under a heading of their own and the console's `rules` says so |
| `carries` | whether its state goes with a save CONVERT carries into the next volume |
| `hooks` | the hooks it listens to; it hears no other |
| `settings` | its own settings (below) |

`Cx` hands the volume, whether the rule is on, and its settings.

**A rule's own settings.** A `Setting` is a `name` for the settings line, a
`label` and a line of `help` for the page, and a `kind`, which says what it
takes and its default:

| kind | takes | on the page | in a hook |
| --- | --- | --- | --- |
| `Switch(on)` | `on`, `off` | a switch | `cx.switch(name)` |
| `Number { default, from, to, step }` | a whole number in the range | the number between two arrows, by `step` | `cx.number(name)` |
| `Choice(&[Choice { name, label }])` | one of the names, the first by default | the labels side by side | `cx.choice(name)`, the name |

A line with another value is refused, saying what the setting takes. A value a
save state or a file still has from a version that took it reads as the default.
`register` refuses a rule with a setting no line could set (a name of two words or
used twice, a choice called `on`), and a test holds the bundled ones to the same.
A way to play the rule differently is a setting of it, not another rule: Upgrade
hints has three (`by`, `lists`, `lesser`).

**Registered by id.** The bundled rules are `piney_rules::bundled::ALL`;
`piney_rules::register(&'static dyn Rule)` adds one more (a test's, a
host's), refused when its id is taken or is not one word; `register_all` adds
several, or none of them when one is refused (a mod's). Hooks reach rules in
that order: the bundled ones, then the registered.

**Reached.** A hook reaches a rule that listens to it and is on, or that
has something under way (its `run` state is not null). So a visit begun
with the rule on goes on to its end when the switch goes off meanwhile
(Dungeons remember's "off mid-visit still records").

## The hooks

Each hook is a variant of `piney_rules::Hook` carrying its view, all
plain data (serde, no references into the game). They are listed once
(`hooks!`), which also makes `HookKind`, `HookKind::ALL` and the name a
script's function has (`HookKind::name`: `dungeon_entered`).

| hook | fires | view | actions taken |
| --- | --- | --- | --- |
| `DungeonEntered` | each dungeon room set-up, after `WORLD_MAN::EntryGimmick`'s setters (`Combat::start_entries`) | the dungeon's key (server, words, dungeon, seed), the field, floor and block, how many breakables the room has; on an entry from outside (the setters ran), `fresh`: story or not, a lake's or not, the idol slot's statue (Gott, Zeit, Spring) and every object the setters placed, each with a handle | `Remove(handle)`, `Breakables` |
| `StatueOpened` | as a room or the dungeon is left, for each idol row at act 1 or 2 | the key, the statue, its row | none |
| `RoomLeft` | as a room is left | the key, floor, block, each breakable dummy's row while it stands (None once broken) | none |
| `DungeonLeft` | as the dungeon is left (after the room's) | the key, every placed object still standing (on the lists, not owned, at rest) | none |
| `FieldLeft` | a field in which the player could act is left for its dungeon, a town or a scene of the story (`World::leave`) | the area (`AreaKey`), every portal, food and symbol its setters placed that still stands. They place it all again, in the same places, as the field is next entered | mail |
| `GameStarted` | the title's New Game, or CONVERT's `ConvGame` (and `--mode world`'s new game) | `carried` | mail |
| `SettingsChanged` | the first frame of the desktop, the title page or The World with the rule on and its settings others than the save's book last told it (`Book::tell_settings`): as the rule comes on, after a new game, a load, `mods reload`, and with each change | `first`: it was not on before, as far as this play goes | what any hook takes |
| `DesktopEntered` | the desktop set up, from the title or back from The World | `first`: from the title; `areas`: how many times the player has gone to an area by a Chaos Gate (`areaCount`) | mail |
| `MailSent` | the event VM's `mail_add` (`NewMail` / `ReadNewMail`), right after the game's own delivery | the mail number, whether it was sent unread | mail |
| `MailRead` | the mailer closes a mail it showed and marks it read (`pre_mode` 7; a mail that waits for a reply is never marked read: it is replied) | its number, and whose it is when it is a rule's (`MailId`: rule, key) | mail |
| `MailReplied` | a reply sent | the same, and the answer (0 the first, 1 the second) | mail |
| `GruntyFed` | a young Grunty has eaten a food in a ranch, of the game's or of a rule's own, after what it does to it (`World::rules_fed`) | the food and how many, the level before and after, its six measures, its kind once grown and whether it runs away for there being one already; the rule's ranch (`RanchId`: rule, who) or none; the place. What a rule's ranch keeps ([ranches.md](ranches.md)) is written before it is told | none |
| `Draw` | the session's first frame of each stage (title, desktop, top page, The World) and in each other place of The World, and the first frame after the rules' switches change or what one that hears this keeps (`Session::ask_looks`); not while the last place's picture fades out | the stage; the place, in The World | `Look` |
| `Operate` | the action button on a target, `CheckOperate(9)` passed and no event taking it, before the menu it opens (`Area::talk`'s `TalkRequest::Menu`) | the target (`Target`: an object by its kind (`ObjectKind`, the base type's menu: box, trapped box, breakable, symbol, statue, food ...), gimmick row and trap; a party member; an NPC; a rule's own person or spot, by the rule and its name for it; else its base type flags) and the menu (`openReqNum`), 0 on a rule's own | `UseItem`, `Taken` |
| `ItemNamed` | a list of the field's menus draws an item's name, each frame (`piney_fieldui::names::Names`): Items, Key Items, Discard, the full bag, a member's items, Status, Equipment, Buy, Sell, Elf's Haven, Trade, the Spring of Myst, Item List; and a `Note` of an item, once, with the menu that is up or -1 | the menu's number; the item (category, row, level, weight, price, and what it `adds` to its wearer: both attacks, defences, accuracies and evasions, the elements, mind and body); whether the list greys it; `member`, on a page of one member's equipment, and `worn`, a piece that member has on; the `wearers`, that member or the party, each with the weapon and the weight the job may wear and what is worn; Kite's `bag` | `Colour`, `Icon` |
| `AreaNamed` | a page of the Chaos Gate writes an area's three words, each frame (`piney_fieldui::names::area_colour`): the rows of the Word List and of the history, and the address at the top of the keyword screen once it has all three, so on New Keyword already while the third is chosen | the menu's number, and the area: the server, the words, and the story area they make there or 0 | `Colour` |
| `ReplyNamed` | the mailer lists the two replies of a mail that waits for one, each frame (`Mailer::reply_list`), once for each | the mail's number, and whose it is when it is a rule's; which reply this is (0 the first, 1 the second); for each of the two, what the event scripts do for it (`Answer`: the mails they send, what they add to the friendship, whether these mails are over), read from their blocks that ask for that reply (`mail_5`, `mail_6`; `piney_game::extra::answers`). Nothing for a rule's mail | `Colour` |
| `MapDrawn` | a town's, a field's or a dungeon's map is about to be drawn, each frame out of battle while the player has it on (`Area::rules_map_drawn`) | which map; the marks it leaves out (`AreaMap::map_hidden`): a field's portals until an orb is spent there, and on a dungeon's floor the portals, gimmicks and stairs the map would mark if their rooms had been entered. A town's leaves out nothing | `Reveal` |
| `PlaceMade` | another town, field or dungeon floor is set up, on its first frame, before any of it is drawn and before what the rules ask to be put is (`World::rules_encounters`): once for each coming, not for each room of a floor, and again where an event took the party elsewhere in between | the place | none |
| `Arrived` | the party has come to another town, field or dungeon floor, on the first frame there on which the player could open PERSONAL (`World::take_arrival`): `ccThGameCtrl` past the test of its button (`Targeting::free`: no menu up, none asked for, the menus not banned, Kite not held or down) and operation 11 open. Once for each coming: another room of the floor, or a scene set up again in the same place, is none; to come back from another place is one, an event's too, in which the player never could act. Nor is the frame that asks for a change of scene, on which `ccGame` has the next place already | the place (`Place`: a town; a field, by its `AreaKey`, the server, the three words and `game.field`; a dungeon's floor, with its area's key) and the one before (none on logging in); the marks its map leaves out, as `MapDrawn` has them, whether or not the player has the map on; what Kite carries (`Carried`: category, id, count), key items aside | `UseItem` |
| `SkillsListed` | a page of a character's skills is made (`SetSkillList`), each frame it is up (`piney_fieldui::skills::listed`): Kite's Skills menu (4) and the TARGET menu after it, or the menu that asks a member of the party for a skill (72) | whose (`member`, by `spcTbl` code); the page (`SkillPage`); the skills it lists, from the top; all they have learned; how many Data Drains Kite has done (`drainCount`) | `Skills` |
| `StorageListed` | a page that tells what Elf's Haven keeps, or how many kinds of it, is up, each frame (`piney_fieldui::storage::room`): Store Items (54) and Withdraw Items (55), and on the discs that count it at the top of their item pages Kite's Items (5) and the shops' Buy (52) and Sell (51) | all it keeps, in the order it is listed in; how many kinds the game has room for, 99 |
| `ShopListed` | a shop's Buy (52) is up, each frame (`menus::shop::wares`) | what it deals in (`Shop`: items, arms, magic, or a rule's own, `Menu`); the server whose town it stands in; what it sells, from the top (`Ware`: an item and what it asks for one) |
| `TownsListed` | the Chaos Gate's list of the other Root Towns (Other Servers, 61) is up, each frame, or the gate looks whether it has any (`menus::gate::towns`) | the town it stands in; those it goes to, from the top; how many the disc has (5, on Quarantine 6), by `game.town`: 0 Mac Anu to 4 Net Slum, 5 Lia Fail; whether this volume's story is over (`clearFlag`) |
| `MusicChosen` | a place's music is about to load (`ccSndSQLoad` in `ccSetupGameCtrl`; `AreaMode::rules_music`) | whose it is (`Music`: a town's and whether the crisis's, a field's by type and weather, a dungeon's by type, a story area's own); whether the disc has none |
| `ScreenDrawn` | the menu task is about to draw the display (`ccMenuCtrl::Disp`; `AreaMode::rules_screen`), each frame in The World; on the title, the desktop and the title page the frame is made (`Session::rules_screen`) | the stage, and the page open there; in The World also what the page has its cursor on (`MenuCtrl::under_cursor`) and whose it is; the place; how far a wider picture goes on past the display's 512, and the HUD's size; whether a menu or a window is up, an event has the screen, a fight is on; the party; the target; everyone on `cmndSortRoot`'s chain, each with name, HP and the point their life bar stands at |
| `MenuOpened` | PERSONAL or OPTION comes up (`SystemMenu`'s first step, `menus::own::list_opens`), from play or back from one of its pages; the START button's menu on the desktop or the title page does (`DtMenu::own_rows`); or a menu of the rule's own (`Book::rows_of`), told to it alone | its name (`List::name`: `Personal`, `Options`, `System`; the menu's own); the place, none outside The World | `AddRow` |
| `MenuAnswered` | the player pushes OK in a menu of a rule's own or on a row of its in one of those lists, or goes back from such a menu. **Told to that rule alone** | the menu's name, a list's `Personal`, `Options` or `System`; the value of the row, null for back; the place, none outside The World | |
| `AreaMade` | `SimGenerateCode` has made three words into an area (`Book::area_made`): as the Chaos Gate shows an address, as the party goes to one, and at the scripts' `area n` past 13. Nothing of it is there yet, and none may be; the gate and the way there each tell of it | the server, the words and the story area they make or 0; what they make (`Plan`: field, sky, level, offsets, dungeon) | `MakeArea` |
| `FoesChosen` | a field or a floor is being made, before its foes' looks are read (`World::new`, `EventRegistry::drawn_from`); not in one whose foes are the story's alone | the place; the area's level; the rows of `enemyTbl` its portals draw from | `Foes` |
| `PortalOpened` | a portal's act leaves 0: the player has come near (`World::rules_encounters`), once for each | the place and the point it stands at; what it holds (`Holds`: `Chance`, `Foes`, `Thing`); how many are left with it in the field, or in the dungeon with all its floors | `Bring` |
| `AreaCleared` | the last portal of a field, or of a dungeon with all its floors (`DUNGEON::SetMagicCircle` makes them all as it is first entered), is through its act 4 and gone, and the game puts up "all portals open" (`entry::Out::AreaCleared`): once, the frame after (`World::rules_cleared`). What came out of it is still to be fought. One the story puts there (`entRoot` 0) does not count as the last | the place, `at` | none |
| `SpotEntered` | the player has come into the circle round a spot or a person of the rule's own (`Book::tread`), looked at each frame of play; told to that rule alone | `who`, its name for it, and the place | mail |
| `SpotLeft` | they have left it, the place itself not | the same | mail |
| `LineSaid` | someone begins to say something, on the desktop, in the set-up and in The World: the speech window opens or changes (`MsgWindow::take_said`; not `ChangeInfo`'s information, nor a help text, `emode` 0x100 with nobody named), or a balloon opens (`ChatMsg::take_said`) | the speaker's name, if there is one; the text as it is shown; the sum a recording of it is named after ([voices.md](voices.md)); whether the game has a voice for it; whether it is a balloon | mail, `PlaySound` |
| `SignalSent` | another rule has sent word (`Signal`), at a hook whose rules have all been told by then (`Book::told`); every rule that is on and listens is told, but not the sender ([mods-together.md](mods-together.md#sending-word)) | whose word it is (`from`); its name and its value, as the sender gave them | mail |
| `FluteBlown` | Kite blows the Grunty Flute in a field where a Grunty he raised can come (`piney_fieldui::flute::blown`), once, before the game picks one or asks. Not where the game refuses the flute, nor with no Grunty grown on this server | the kinds that can come, pen by pen (`ccPgAdultCheck`, 0 to 8); whether this disc's flute asks the player (Mutation's on, and Japan's Vol. 3 on) | `AskGrunty`, `Grunty` |
| `SaddleButton` | Triangle is pushed on a Grunty's back in a field while it looks for nothing (`piney_world::rules::saddle_button`), before the ride's own frame, on every disc | its kind (0 to 8); what that kind has a nose for in the later volumes (`Sought`: `Food`, `Dungeon`, `Portal`; on a disc without the table, Mutation's); whether the game has it look by itself (Outbreak's on, and Japan's Vol. 3 on) | `Search` |
| `ItemShown` | the game is about to stop and tell of an item in a window (`GetItemMenu`, menu 29, `piney_fieldui::menus::getitem`), before the item goes in: a chest's, a trapped one's, a statue's, a breakable's, a virus core's, a food's, a Data Drain's, a scene's. Once for each item. While a rule listens, the stop those menus make first waits for the answer, so there is none when the window stays shut | the item (`Carried`); from where (`Source`); whether there is `room` for it: a place in the bag, and fewer than 99 of it | `NoWindow` |
| `Chord` | a face button is pushed while a shoulder button is down (`AreaMode::rules_chords`), before the frame's own tasks: in play, where the player could open PERSONAL (`World::may_open_menu`, as `Arrived` tests it) or CHAT (`may_open_chat`) and is not in the saddle, or over a row of the Items or the Skills page, of CHAT, of a member's own orders (71) or their skills (72). The shoulder is the one pushed last | `hold` and `press` (`Button`); `on`, the row under the cursor (`Row`: `Item`, with how many and whether the page would use it at all, `Skill`, or `Order`: whom it is for and what), none in play; `party`, Kite and those with him in the order of their panels (`Member`: the character's number, the name, whether the pad drives them, whether it could now, HP and SP with the most of each) | `Taken`; in play `UseItem`, `UseSkill`, `OrderParty`, `Unasked` |
| `ButtonHeld` | a shoulder button has been down by itself for more than 10 frames where a chord could be made, each frame | which, and `on` and `party` as at `Chord` | `Offer` |
| `InfectionMoved` | Kite's infection (`saveData.erosion`) has moved: after a Data Drain's rules, its drops picked by the game's own number and its side effect not rolled yet (`World::data_drain`), or down with the foes felled on a frame (`ccExpDistributor`) | from and to, in per cent, and by what (`InfectedBy`: a drain, with its skill, or foes felled). A drain that finds it full is told as 100 to 100 | `Infection` |
| `ExperienceGained` | a character is about to be given experience: at a foe's fall (`ccExpDistributor`, 91 frames into it), once for each foe and each who gains any, in the order of the 18 characters. The dead, those at level 99 and those out of the party without the save's two flags are not told of, as the game passes them over | who (`member`, the character's number, 0 Kite) and whether in the party; their level and what they have of the 1000 to the next; what the game gives, 0 for a share too small; what it gives one of their level who is in the party (`full`), of which one out of it gets 60 %; and by what (`EarnedBy`: a foe felled, with its level) | `Experience` |
| `ActionButton` | the game reads the action button, each frame it does, pushed or not: `ccThGameCtrl` past its tests before `CheckOperate(9)` (`Targeting::frame`: no menu up, no skill running that bars it, no event leading Kite, not held or down) with operation 9 open; and an event's wait for the player's blows (`player_skill`, by the confirm button) | whether it is `pushed` on the frame, all the game goes by, and `held`; Kite's command target (`Aim`: a `Target`, a foe by its table and row, and whether a blow lands on it from where he stands: alive, and 450 on the ground to its edge, as `ccPlayer::CheckNote` measures); whether a blow of his still runs (`busy`: the game starts no other); whether the party is in a fight | `Push` |
| `WallMet` | a wall is in Kite's way, each frame it is: his step (`HitCheck`, from `ccPlayer`'s motion) ends elsewhere than it would with the same ground and the same bodies but no walls. It stops him, turns him aside along it, or pushes him out where he stands in it. Not told of a Grunty he rides, which the game's walls do not stop, nor of the members who follow him | the map (`Map`); in whole units of the world, where he is, where the step ends without the wall and where with it; whether the party is in a fight | `Pass` |

### The hooks the events make

Where the game does something the journal hears of, its code raises an event
(docs/port/events.md). `piney_rules::happened` turns those into hooks, so
they need no point of their own: a new event becomes a hook by a line there.
They are told at the end of the frame, in the order raised, to a rule in The
World (`Session::tell_rules`); each has `at`, the place, or nothing in a scene
of the story that is none. What they tell of is done by then and in the save.
All take the mail actions, and those of any hook.

| hook | the event | view, besides `at` |
| --- | --- | --- |
| `FightBegan` | `FightBegan`: the battle mode comes on (`ccGame::SetInBattle`, which waits 60 frames between two changes) | `party`, Kite and those with him as the frame leaves them (`Member`) |
| `FightEnded` | `FightEnded`: it goes off, the foes felled or left behind. Not where the party leaves the place in the middle of a fight | `party` |
| `BlowLanded` | not an event's: `EntryAffect` 1 and 3 as they land, the port's own and a rule's left out, told before the frame's events ([blows.md](blows.md)) | whose blow and whom it met, each a `Target`; whether it was a poison's; the amount, none for a miss; the HP it found |
| `SkillUsed` | not an event's: `_ccSkillRequest` with a skill that is no plain blow, of a character's own or of a boss's; told as `BlowLanded` is, before it ([healing.md](healing.md)) | whose and at whom, each a `Target`; the skill, its page of the Skills menu, whether it heals, its SP |
| `Healed` | not an event's: `EntryAffect` 7 to 10 as they land, a rule's own left out, told after the blows | whose doing and who got it, each a `Target`; where from (`Origin`); the skill; HP or SP (`Pool`), how much, what it found and the most there can be |
| `MemberFell` | `MemberFell`: one of the party, Kite too, goes down (`dead` 2) | who; the foe whose blow it was, none for a poison's or an event's; `party` |
| `MemberRevived` | `MemberRevived`: one who was down is brought back (`dead` 5) | who; `party` |
| `FoeMet` | `Fought`: an enemy's entry, a boss's start and each later form's | the foe (`Foe`: a boss or not, its row of `bossTbl` or `enemyTbl`, the rule that has made it and what that calls it, where it is). Takes `Make` and `Scale` |
| `FoeFelled` | `Defeated`: an enemy at the end of its death, a boss leaving with no HP, by its last form | the foe |
| `ProtectBroken` | `ProtectBroken`: Data Drain works on it now | the foe |
| `FoeDrained` | `Drained` | the foe, and what the drain gave |
| `ItemGot` | `GotItem`: into Kite's bag or his key items | the item with its count, and from where (`Source`: a chest, a trapped one, a statue, a spring, a shop, a drop, a trade, a gift, a drain, the story) |
| `ItemSold` | `Sold`: out of Kite's bag to a merchant | the item with its count, what a shop asks for one, and the gold he got for all |
| `ItemUsed` | `UsedItem`: an item used (`ccUseItemRequest`), by Kite or by a member | who; the item, a count of 1; on whom (`Target`: a member or a foe), none on a thing |
| `ItemGiven` | `Gave`: a present to a member | who, and the item |
| `SkillLearned` | `LearnedSkill` | who, and the skill's row |
| `LevelGained` | `LevelUp` | who, and the level reached |
| `StoryEnded` | `StoryEnded`: an event of the story closed by its own script | its number |

`Entered` and `FloorChanged` make none, as a rule has `Arrived` for them, and
`Saved` none, as what a rule changed then would not be in the save.

The objects' things (`Thing`) are an object kind (a portal, or a
gimmick: a box, a food, a statue, a breakable), the row (`ent.id`; a box
is 0), the floor, block and place (x, y as float bits); `Thing::matches`
compares two within a unit, as an object placed again from the same seed
lands.

## The actions

`piney_rules::Action` (more come with more hooks; `piney-mods` has to give
each one a function, or its tests do not build):

| action | at | what |
| --- | --- | --- |
| `Remove(handle)` | `DungeonEntered` (fresh) | the placed object deleted (`delete_magic_circle` or `delete_gimmick`), after every draw was made |
| `Breakables(Vec<Breakable>)` | `DungeonEntered` | the room's dummies in order: `Game` (the row drawn), `Stands(row)`, `Broken` (none placed); `fieldrand(4)` is drawn for each all the same |
| `Deliver { key, mail, read, order }` | any hook | the rule's mail `key` delivered (new, or read), then moved in the order list: `Last`, `First`, `Before(n)`, `After(n)`; once (a mail in the list already is left alone) |
| `MarkRead { key }` | any hook | the rule's mail marked read when it is new or seen |
| `Claim { slot, key, mail }` | `migrate` only | an older port's mail in a port slot taken as the rule's |
| `ListArea(n)` | any hook | story area `n` on its server's Word List, at the top, and its three words held, as the scripts' `gate_add` does it (`SaveData::set_gate_list`). Left alone when it is on it already or the disc gives it no address |
| `Note(Note)` | any hook | a line on the right of the screen below the map, for 120 frames of the field, four seconds: `Item`, its icon, its name and how many, in the colour `ItemNamed` gives it, `Skill`, its name and its SP, `Pictured`, a text after an `Icon`, or `Text`, in the letters of [text.md](text.md), at most 320 wide, a longer one broken at its spaces into as many as five lines. The newest is the lowest, and five fit. They are drawn with the field's interface (`piney_fieldui::notes`), on the desktop and the title page with that of the menus there (`piney_fieldui::desk`); under a menu, in an event and while the world stands still they wait |
| `Air(air)` | any hook | the place has this fog, this much of it over its sky, and this light on its characters, until it is left, the rule is off, or a rule says otherwise ([air.md](air.md)); the default is the game's own |
| `TownMap(map)` | any hook | the Root Town has this map, a mod's picture and signs on it, in the look of the towns' own, until it is left, the rule is off, or a rule says otherwise ([town-maps.md](town-maps.md)); `None` is the town's own |
| `PlayMusic(tune)` | any hook | a mod's recordings in place of the place's own music and of its battles', until it is left, the rule is off, or a rule says otherwise ([music.md](music.md)); the default is the game's own |
| `ClearScenery { which, gone }` | any hook | these of the trees, rocks and huts of the field (`Cx::scenery`, by `Landmark::id`) are neither drawn nor in the way, or are there again; until the field is left or the rule is off ([spots.md](spots.md#what-the-game-has-standing-in-a-field)). The way into the dungeon and a lake stay |
| `PlaySound(sound)`, `StopSound(name)` | any hook | a mod's recording or a sound effect of the game's, once or on and on, from everywhere or from a point, a person, a spot or a foe ([music.md](music.md#sounds)) |
| `ShowButton(button, shown)` | any hook | the button's sign in the texts and the windows is the player's key for it, these words or a mod's picture, at all times or while the pad or the keyboard is played with, wherever the game goes, until the rule is off or a rule says otherwise ([buttons.md](buttons.md)); the default is the game's own |
| `UseItem { cat, id }` | `Operate` | the item used on the target in place of the menu, as Items then Target use it (`del_item`, `ccUseItemRequest`, the menu closing as an item used at once closes it); only when the bag holds one and the Target menu would list this target for it (`menus::target::candidates`), else the menu opens as ever. The menu opened is the one asked for; its handler gives way on its first frame (`MenuCtrl::use_instead`) |
| the same | `Arrived` | the item used at once on Kite, as Items uses a book or a tool: Items opened without its window or sound (`OpenMenuNWD`), the world asleep under it, its handler giving way on its first frame to `del_item` and `ccUseItemRequest`. Left undone, and no menu opened, when the bag holds none or Items would not use it so there (`menus::item::at_once`): an item that wants a target, a key item, anything but a book in a town. Nor the Sprite Ocarina, which asks a question first |
| the same | `Chord`, in play | as `UseSkill` |
| `UseSkill(row)` | `Chord`, in play | a skill or an item of Kite's used as Skills and Items use the row chosen there, without the page (`menus::quick`): the page asked for without its window, its handler giving way on its first frame to the use, or to TARGET (65) where there is someone to choose; Cancel there ends it. Where the page would refuse (in a town, short of SP, a Data Drain held back, no one in reach) its help is a line at the side, as is that the bag has none left or that Kite does not have the skill now. The page's own cursor stays where it was |
| `OrderParty(order)` | any hook; `Chord`, in play | an order to those with Kite, or to one of them, given as CHAT gives it ([orders.md](orders.md)). At `Chord` a use as `UseSkill` is, its question the members' (73); while Kite is held or down it is the only one. Anywhere else it waits for the first frame CHAT could be opened in and asks nothing (`Book::take_order`, `AreaMode::rules_order`) |
| `Unasked` | beside a use at `Chord` | no question: it goes to the target the action button is on, if TARGET would list it, else to the first on that list |
| `Taken` | `Chord`, `Operate` | `Chord`: the two buttons are the rule's: the game hears nothing more of them until each is let go. A use does this too. With neither, both are the game's. `Operate`: the menu it would open stays shut, and one the rule asks for comes |
| the same | `Operate` | the menu it would open stays shut; one the rule asks for comes |
| `Offer { press, what }` | `ButtonHeld` | a line that says what `press` does, up on this frame: its picture and a `Note`, an item with how many the bag holds, grey when it could not be used now. They stand in the notes' place, and over a page in the map's |
| `Look(Look)` | `Draw` | the frames drawn so until the port asks again (`piney_render::Looks`, which the GS reads). `Fog { drawn, colour }`: what goes onto the picture in that way (`Opaque`, `Mixed`, `Added`, `Subtracted`, by its blend) fades into `colour` and not into the scene's fog. With no `Look`, the GS's own drawing. `Picture { name, paint }`: the picture of that name, as [textures.md](textures.md#what-a-picture-is-called) names them, wherever it is drawn. `Paint`: as another picture of its file and size (`instead`); its hue turned by so many degrees, its saturation and its lightness in per cent of their own (`hue`, `saturation`, `light`); and that only where it plainly differs from another picture of its file (`unlike`), which picks a coat out of a person drawn in two; and only colours of some hues (`hues`). A mod's picture for the one shown is drawn as it is. `Model { name, instead }`: the body of the game's file `name`, or one model of it (`cw1hsw00+MDL_cw1hsw00`), as the shape `instead` a mod has ([models.md](models.md)). `Beside { name, shape }`: such a shape beside it, on its bones, and it as ever |
| `Colour([r, g, b])` | `ItemNamed`, `AreaNamed`, `ReplyNamed` | the name, its icon and its count, the area's words, or the reply, in that colour, 128 full. Where the list greys the item the colour is brought down to the grey's brightness, so it still looks out of use |
| `Icon(icon)` | `ItemNamed` | that picture beside the name in place of the category's: `Item`, another category's, or `Picture`, a mod's own by its name ([icons.md](icons.md)), as dark as the name where the list greys it. Also on the page of one piece of equipment, and beside the piece worn at the top of Equipment, whose names keep their colour. A page with no icons, Key Items and the Spring of Myst, shows none |
| `Reveal(place)` | `MapDrawn` | the mark at that place of `hidden` drawn on this frame's map as the map draws its own. An unseen room itself is no mark: `DUNGEON::ShowMap` builds a room to scan it, with draws from `fieldrand` |
| `Skills(rows)` | `SkillsListed` | the page lists these rows of `skillTbl` instead, at most 20; a row the disc does not have is left out. Nothing is learned and nothing saved. What is listed can be used as any other: Kite by his SP and the skill's own tests; a member asked for one they have not learned says that they cannot (`Party::check_skill_list`) |
| `Room(kinds)` | `StorageListed` | Elf's Haven has room for so many kinds of item, fewer or more than the 99, of each up to 99 as before; below |
| `Sells(wares)` | `ShopListed` | the shop sells these instead, from the top and at these prices, 0 to 9999999, or below 0 for the game's; an item the disc does not have is left out. What it gives for an item stays half the game's price, so one sold below that can be sold again for more |
| `Towns(towns)` | `TownsListed` | the gate goes to these instead, from the top. One the disc does not have is left out, and so is the one it stands in. A town with no row in the game's page goes by the name on its loading card |
| `Music(music)` | `MusicChosen` | this plays there instead, and starts as it does in its own place; one with no bank on the disc is silence |
| `Show(drawing)` | `ScreenDrawn` | a text, a box, a window's frame, an icon or a mod's own picture on this frame, over the display or under it ([screen.md](screen.md)) |
| `HidePiece(piece)`, `MovePiece { piece, by }`, `SizePiece { piece, percent }` | `ScreenDrawn` | a part of the display left out of this frame, drawn so much further right and down, or so large in its own corner (`Piece::SIZED`); what it does goes on |
| `Menu(menu)` | any hook | a menu of the rule's own ([menus.md](menus.md)), or by its `page` the game's Buy or Trade page with the rule's goods ([counters.md](counters.md)), as soon as the player could open PERSONAL (`AreaMode::rules_menu`), or at `MenuAnswered` in the place of the one just answered. A rule has one of a name waiting, the last asked for; more than eight in all do not wait, and none is kept with a save |
| `Put(put)` | any hook | a foe, a treasure box or a portal in the field or the dungeon's room the player is in, or a person, a spot or a thing that stands there or in a town, on the next frame of play ([encounters.md](encounters.md), [people.md](people.md), [spots.md](spots.md)); at most 32 wait, and none once the place is left |
| `Walkers(walkers)` | any hook | in a town, the player characters who walk about it do so over these ways and trade these things, or nobody does ([walkers.md](walkers.md)); until the town is left or the rule is off |
| `Ranch(ranch)` | any hook | in a town that has none of the game's, a young Grunty lives there and grows up ([ranches.md](ranches.md)); until the town is left or the rule is off, and what has become of it is kept beside the save |
| `Send { who, errand }` | any hook | a person of the rule's own walks or runs somewhere (`Errand`), or leaves; a spot is gone; at most 32 wait |
| `Bring(foes)` | `PortalOpened` | these foes (`Monster`: a row and its `Traits`), eight at most, come out in the place of what it held |
| `Make(traits)` | `FoeMet` | the foe that has come has this name, size and colour, these numbers, spells and blows ([foes.md](foes.md)); not a boss |
| `Scale(might)` | `FoeMet` | the foe that has come has so many per cent of its numbers; a boss with its parts and in each row it takes ([foes.md](foes.md#how-strong-it-is)) |
| `MakeArea(wish)` | `AreaMade` | the area is made with these (`Wish`), each kept to what the game has, the rest as the words have it ([areas.md](areas.md)). Of a story area only the sky |
| `Foes(rows)` | `FoesChosen` | the area's portals draw from these; a row the disc does not have is left out, and with none left they are the game's |
| `Instead(item)` | `ItemShown` | this item, (category, number), in its place |
| `AddRow(row)` | `MenuOpened` | a row below the list's own, until the list next comes up; at most 32 rows with the game's, and 256 in a menu of the rule's own |
| `Lead(id)` | any hook | the pad drives this character of the party, 0 Kite, and Kite follows and fights by the party's AI ([party-lead.md](party-lead.md)); taken before the next frame's tasks (`World::rules_lead`). Left undone in a town, in an event, for one who is down or not there. Kite is back by himself when an event begins, the one who leads falls or leaves, he mounts a Grunty, or the rule that asked is turned off |
| `Heal { member, hp, sp }` | any hook | this one of the party, by the character's number, gets so much HP and SP back, up to the most they can have: `EntryAffect` 7 and 8 by no one, so the numbers fly as a healing's; taken before the next frame's tasks (`World::rules_party`). Left undone in a town, for one who is down or not there |
| `Revive(id)` | any hook | this one of the party, who is down, is brought back as by a Resurrect (`EntryAffect` 20) |
| `GiveItem { member, item }` | any hook | so many of an item into a character's bag, by the game's own `add_item`: 99 of a kind at most, nothing where the bag has no place or the disc no such item. No `ItemGot` tells of it |
| `TakeItem { member, item }` | any hook | so many out of it (`del_item`), or none at all where it holds fewer |
| `Gold(n)` | any hook | Kite's gold raised by so much, or lowered, kept in 0 to 9999999; before the next frame |
| `Raise { member, stat, by }` | any hook | one of a character's lasting numbers (`Stat`: the 18 of `ccSpcParam` the books and levels raise) raised by so much, or lowered: 1 to 9999 for the most HP, 0 to 999 for the others; before the next frame |
| `GiveWord(n)` | any hook | Kite has this keyword. Left undone for one the disc does not have |
| `GiveExperience { member, by }` | any hook | so much more in the character's `exp`, before the next frame; `CheckLevelUp` makes a level of each thousand, one a frame, where they fight |
| `GiveAddress(id)` | any hook | the character's bits in `partyMemberFlag` and `partyMemberExp`, as the scripts' `member_add` sets them |
| `Join(id)` | any hook | the character into the party (`World::join`): in a Root Town by `ccParty::AddMember`, one the registry does not hold built at the Chaos Gate; elsewhere registered with a slot, for the next place's set-up to build. Left undone where it is full |
| `Part(id)` | any hook | out of it (`ccParty::DelMember`); in a field the body stays where it is, as when the scripts do it |
| `Unharmed { member, on }` | any hook | kept at the most HP and SP after every frame, and got up by the game's revival where one frame's blows were more (`World::keep_well`, the console's `god` for the whole party). Until it is taken back or the rule is off; not in the save |
| `ScaleHarm(share)` | any hook | what one side does to the other is so many per cent of what the game says, from 0 to 1,000 ([blows.md](blows.md#how-much-harm-is-done)). Until the rule says otherwise of the same two or is off; not in the save |
| `SetClass { member, class, weapon }` | any hook | the character is of this class in the save, once the player could open PERSONAL: the weapon of that row of its list in their hands, or with none the best of it in the bag, else its first; armour too heavy for it changed likewise, what comes off into the bag. Nothing is changed where that has no room for it, said in the log ([classes.md](classes.md)) |
| `MoveAs { member, set }` | any hook | the character's clips are those of the set of that name in their body's file, a mod's, from the next frame on: one that goes round at once, one that ends after it has ended ([moves.md](moves.md#sets-chosen-while-the-game-runs)). With no set the file's own. Until a rule says otherwise of the same one or this one is off; not in the save |
| `ScalePace(pace)` | any hook | the plain attacks of one side, or of one character, are played at so many per cent of the game's speed, from 25 to 400 ([blows.md](blows.md#how-fast-it-is-swung)). Until the rule says otherwise of the same ones or is off |
| `ScaleHealing(share)` | any hook | likewise what is healed, by whose doing it is, who gets it, where it is from and whether it is HP or SP ([healing.md](healing.md#how-much-is-healed)) |
| `CarryLimit(limit)` | any hook | nobody is given more of an item than this, or of a category's each or all together ([carrying.md](carrying.md)). Until the rule says otherwise of the same goods and the same one, or is off; not in the save |
| `Harm { whom, hp }` | `BlowLanded` | `EntryAffect` 1 of so much on the one whose blow it was or the one it met, by the other |
| `HarmFoes(hp)` | any hook | `EntryAffect` 1 of so much from Kite to every foe standing, 9999 at most |
| `BreakProtects` | any hook | every foe's `pp` 0 for 1800 frames, with what a breaking hit raises |
| `Go(way)` | any hook | `Town(n)`: `ChangeArea(0, n)`, as Gate Out goes; `Area(words)`: the Chaos Gate's own way to the area three keywords make. As soon as the player could open PERSONAL (`AreaMode::rules_go`); not taken along to another place |
| `SetRule { id, setting, to }` | any hook in The World | a rule's switch (`setting` None) or one of its settings, from the next frame on. The program keeps it in `settings.toml` beside the launcher's own, but not while it plays a pad log |
| `Signal { name, value }` | any hook | every other rule that listens is told at `SignalSent`; those sent in answer too, 32 at one hook at the most |
| `As { rule, saved, run, does }` | any hook | what another rule did when this one called it (`Others::call`): its state then, and its actions carried out as its own ([mods-together.md](mods-together.md#for-the-port)) |
| `AskGrunty` | `FluteBlown` | the player is asked, by the list the later volumes' flute opens; its help line is the port's own words on a disc that has none. Cancel goes back to the key items |
| `Grunty(kind)` | `FluteBlown` | the Grunty of that kind comes, unasked; left undone when none of that kind can |
| `Search(what)` | `SaddleButton` | the Grunty looks for the nearest of these, whatever its kind, says so and takes Kite there, by the game's own search ([grunty-ride.md](../engine/grunty-ride.md#the-search-in-a-field)); with none about it says that. The stick, Triangle and standing still do what they do from Outbreak on |
| `NoWindow` | `ItemShown` | the item goes in at once, with the sound the window makes, and nothing stops. Left undone where there is no room for it: the game's window says that he has enough, or asks what to throw away |
| `Infection(n)` | any hook | the infection is `n`, kept in 0 to 100, before the next frame; at `InfectionMoved` in the place of what it was going to be, and the side effect's roll and row read it from there |
| `Experience(n)` | `ExperienceGained` | they are given `n` instead, 0 at least. The number over a member of the party shows it, none at 0, and the game's own check makes the levels of it, more than one at once if it reaches; at most what the game's 16 bits hold with what they have |
| `Push(on)` | `ActionButton` | the button counts as pushed on this frame, or as not. What it then does is the game's: a blow, a box's menu, someone spoken to |
| `Pass` | `WallMet` | this frame's step is the one without the wall. The ground still carries him, and where there is none under him he keeps his height; people, foes and boxes stand in his way as before |

**What a shoulder button does at its push waits while a rule listens to
`Chord` or `ButtonHeld`** (`piney_input::chord::Chords`), or holding one for a
chord would do it first: in play L2 (the camera's type) and the camera's reset
(R2 in schemes A, L1 in B), on the two pages all four, which turn them. The game
hears of such a push as the button is let go, if that is within 10 frames and no
chord was made with it. What a button does while it is down, turning the camera
or zooming, it does from the first frame on. With no rule listening the pad is
handed on untouched.

The mail actions, `ListArea`, `Note`, `Menu` and what is given or taken are taken by
the book itself at every hook; the others go back to the hook's point, and a point that takes none says in
the log what it left undone (`Book::tell`).

**Gold and stats wait for the next frame.** They are in a character's record
(`ccSpcParam`), of which a frame of The World has a copy of its own
(`Combat::load_records`) that it writes over the save's as it ends. The book keeps
such a gift until `Book::settle`, before the next frame, wherever the game is. The
bag and the keywords are in no such copy.

`Cx::save` is the save as the hook finds it, to read; `Character::of` puts a
character's record in plain words: level, experience, gold, the 18 numbers and what
they have on. Beside it `Cx` has where everyone is: the `party` and where each `stands`,
the rules' own `people`, the `place`, the way into the field's dungeon (`entrance`), what
stands in the field (`scenery`), and the dungeon's statue (`idol`), told each frame of
play and, for a room, before `DungeonEntered`.

## State

`SaveState::rules` is a `Book`: the switches and settings (`Config`,
refreshed from the session each frame) and each rule's `State`. Being
in the save state, it goes into save states and their files and into the
rewind ring with nothing else to do. A `State` is:

- **saved** — JSON text the rule reads and writes as any serde type
  (`state.saved::<T>()`, `set_saved`); `null` is nothing. It goes with
  the save (the sidecar).
- **run** — the same, for what is under way in the running game only: a
  load clears it, a save does not keep it; not null, the rule is reached
  while off.
- **mails** — the rule's port mails: its key, the slot the book gave it,
  its text.

The state is JSON text, not a Rust type, so a host outside Rust hands
the same bytes in and out, and the save state needs no type per rule.

**A new game** clears every rule's state; **CONVERT** keeps the states
of the rules that carry (`Book::carried`), less what was under way.

### Elf's Haven past the save's 99

`Room` lets the storage have more kinds than `plItemList` has places. What is
past them is no rule's state but the book's own (`Book::beside`,
`piney_rules::haven`), so that no rule, and no two of them, can lose a player's
items:

- the save's places are filled first. When one comes free, taken out here or by
  the save editor, the first item beside the save, in the game's own order,
  moves into it. A save taken to a PS2 has the 99 it can hold.
- the pages of Elf's Haven, their counts and the Ryu Book's Item List read both
  as one list, in the order `AddItem` sorts by.
- `Room` is asked for what goes in only. With the rule off nothing more goes in
  past the 99, and all that is there can be taken out.
- it goes with the save in the sidecar (`haven`), a new game clears it, and
  CONVERT carries it whatever the rules' `carries` say.

### The sidecar

Beside the card's slot file `dhdataNN` the save writes `dhdataNN.rules`,
one file for every rule:

```json
{ "format": 2, "slot": "<blake3 of the slot file>",
  "rules": { "old_worlds": { "saved": null, "mails": [ ... ] },
             "dungeons_remember": { "saved": { "dungeons": [ ... ] }, "mails": [] } },
  "haven": [ { "cat": 9, "id": 50, "count": 2 } ],
  "rows": { "numbers": { "area.words.lantern": 305 }, "kept": {} } }
```

`rows` has the numbers that the rows [mods add by a name](tables.md#a-row-by-a-name)
had as the save was written, those alone that the save, the Haven or a rule's `words` have, and
what it had of those whose mod is gone (`kept`). A load puts them right before a rule is asked anything, three
`words` in what a rule has saved with them; whatever else a rule saves of such a
row it has to save by its name.

A rule with nothing saved and no mail is left out, and so are `haven` and
`rows` with nothing in them; with none of the three the file is removed, so a player
with no rule keeping anything gets none.
One file per slot, not one per rule: the card's moves (import, the save
editor, its undo, the pad log's card) handle one name beside a slot
already, and a rule added later needs nothing from them. A load takes the
file only when its hash is the slot's (any other bytes: no state), then
offers the older port's data to every rule's `migrate`, on or off (it
moves data, never changes play).

**0.1.13's `dhdataNN.nocheese`** (format 1, the dungeons alone) still
loads: its dungeons are handed to Dungeons remember's `migrate`. The next
save writes the `.rules` and removes the `.nocheese`. Until then the save
editor re-stamps each file in its own layout, and import and undo carry
both names.

| what | the sidecar |
| --- | --- |
| a save over the slot | written for the new bytes, or removed (with any `.nocheese`) |
| a whole save directory imported | comes with it; the replaced one goes to the backup |
| a lone slot imported | the source's beside it comes along; the one it replaces is backed up and removed |
| the save editor | backed up with the slot, then bound to the edited bytes; the save is shown and written with the rows' present numbers |
| the editor's undo | put back from the backup (removed if there was none) |
| a pad log's card | recorded with the slot files |
| CONVERT | the previous volume's, read for the rules that carry |

## The port's mail

A rule's mail is its own content (`MailText`: title, from, photo row or
a mod's picture in its place ([icons.md](icons.md)), lines, up to two
replies), handed to the book with `Deliver`. No rule
names a mail number. The book gives each new mail key a **port slot**
from the save's unused range, `PORT_SLOTS` = 375..512, highest first, not
used in the save and not held by another rule's mail, and keeps the
mapping in the rule's state (so in the sidecar). The volumes' own mails
are 0-325 on Infection and 0-374 from Mutation on, so the range is free
on every volume and a slot stays the
same from volume to volume, as a carried save needs. Helba's mail, the
first ever given, is 511, the slot 0.1.13 used.

The mailer shows a rule's mail over its slot (`content::port_mail`,
taken from the book at each `AddMailList`); its table is the game's alone.
The game reads a save's mail order list as indexes into its own table,
so a card holding a port mail is for the port.

A save of 0.1.13 or before holds Helba's mail in 511 with nothing to say
whose: at load the book offers the port slots the save uses that no rule
holds (`Legacy::unclaimed`), and Old Worlds claims 511.

## Switches and settings

- **The launcher's Mods page** ([launcher.md](launcher.md), Mods)
  has every rule from its manifest, a mod to the player, with its switch and
  its own settings, written as the lines below. The Gameplay rows 0.1.13 and
  0.1.14 had for two rules (`no_cheese_dungeons`, `old_worlds_mail`) are
  read as their rules' lines and rewritten so
  (`piney_game::settings::RULE_ALIASES`).
- **Any rule**: `settings.toml` lines `rule.ID = on|off` and
  `rule.ID.SETTING = VALUE` (read, and written back as they were), and
  the console's `rule ID on|off`, `rule ID SETTING VALUE` (for the run),
  `rule ID` (how it is set, and what each of its settings takes and does)
  and `rules` (each rule, on or off, its settings and line).
- **The pad log** gets a `rule ID on|off` line (and one per setting) at
  power-on and at each change; the session takes the line as the console
  does, so `--replay` switches the rules as the run had them.

## Adding a hook

A hook is for every rule that may want the moment, not for the one it is added
with:

1. Name it for what happens in the game (`ItemNamed`), never for a rule.
2. Fire it wherever that happens, not only where the first rule needs it.
3. The view is the facts a player could know there. Nothing in it is worked out for
   a rule: whether a piece is an upgrade is the rule's to say.
4. The action is a plain effect with its values in it: a colour, an item used, an
   object removed. An action that only switches on something the engine then works
   out is a setting.
5. What holds for any rule is the port's: a colour over a greyed name is dimmed, a
   random draw is still made.

## Writing a rule

1. A unit struct, a `static Manifest`, `impl Rule`. Listen only to the
   hooks it needs; match on the `Hook` variant and return actions.
2. Keep everything in `State`: `saved` for what goes with the save, `run`
   for what is under way. Write `null` (None) when there is nothing, so
   no sidecar is made for it.
3. Mail: give each mail a key of the rule's own and `Deliver` it; the
   book finds the slot. `MarkRead` by key.
4. Add it to `bundled::ALL` (or `register` it): the Mods page, the
   settings lines, the console and the pad log have it and its settings
   from the manifest.
5. Tests: the rule's own unit tests on the book (no disc: hand it views),
   then a session test.

`bundled/dungeons_remember.rs` is the model of a stateful dungeon rule,
`bundled/old_worlds.rs` of a mail rule; `session::tests::rules` has a toy
rule that removes every box.

## A host of other rules

`crates/piney-mods` is one, for scripts ([mods.md](mods.md)): behind one
`impl Rule`, a manifest read from a file, each call's view and `Cx` turned
into the script's values through serde, the state's `saved` and `run` in and
out, actions out, a count of steps for each call and no other way into the
game. Another kind (a WASM module) would do the same.

A host registers before anything asks which rules there are: the settings
are read against `piney_rules::all()`, and so are the launcher's page, the
console and a pad log's `rule` lines.

## Tests

- `piney-rules`: the book with a toy rule (off changes nothing; on, it
  acts and keeps its state; a load offers an unclaimed slot), the mail
  placement, the sidecar (its slot's alone; a `.nocheese` reads), each
  bundled rule's logic, the `rule` lines.
- `piney-game` `session::tests::no_cheese`: the 653 tests unchanged, on
  the rule.
- `piney-game` `session::tests::rules`: the toy rule `no_boxes` removes
  every box at entry and its count comes through a save and load, a state
  file, the rewind and a recorded pad log replayed on a new session, frame
  for frame; `no_rule_on_plays_as_main` (every rule off: Infection's walk
  equal to 653's fixture, the later volumes' equal to the fixture walk
  with the port's mail slots left out of the hash); Helba's mail on each
  later volume's new game (and none with the rule off, the save otherwise
  identical), Infection with it off (the game's three alone), through a
  state and the rewind, carried Infection to Quarantine (as it was, or
  read and first for a save that never had it, none with the rule off);
  a 0.1.13 save (511 and a `.nocheese`) loads, migrates and saves as
  `.rules`.
- `piney-game` `session::tests::map_drawn`: in an ordinary field (0, one
  made of keywords) the map with Portals shown on is the map after an orb's
  `ShowMap`, and after an orb the rule adds nothing; in a dungeon the map is
  the game's until the rule's option is on, and then has one mark more for
  each portal in a room not entered.
- `piney-game` `session::tests::arrived`, on every disc: in a field out of
  the gate one orb goes and its portals are on the map; in a dungeon each
  floor is one arrival and takes one orb, another room of it, a floor lit
  before and the field outside none. With the menus banned, or operation 11
  shut, the arrival waits. With no orb in the bag, the frames, the save, the
  generators and the sound are those with the rule off.
- `piney-game` `session::tests::infection`: a goblin drained at 99 % fills
  the infection, and with Infection limit on leaves it at 99 with the same
  drops; foes felled lower it by 2 to 4 each, told as one move a frame.
- `piney-game` `session::tests::experience`: the first field's goblins
  felled tell of Kite and of Orca once for each, with what the game then
  gives them; at 1000 % both gain ten times that, levels and all, at 0 %
  none, and the hook is told the same.
- `piney-game` `session::tests::keep_attacking`: the button held is one blow
  of Kite's, with the rule on a row of them until it is let go; by one press
  they go on, and after the next press none starts.
- `piney-game` `session::tests::through_walls`: in a town, a field and a
  dungeon, BlackRose with him, Kite runs to the nearest wall and stops; with
  the rule on he goes on through it, with it off again he comes back in (a
  wall stops from its front alone), and with it on he runs on round the map's
  edge.
- `piney-game` `session::tests::kites_outfit`, on every disc: a frame of Mac
  Anu is the game's own by the outfit the story has him in, and by the other
  differs at him and his face in the HUD alone; turned by 240 degrees the red
  is blue there and nothing else has changed.
- `piney-game` `session::tests::later_drains`: with the rule on in Infection
  Kite drains from the Skills menu by Drain Arc, 2128 Drain and Drain Heart,
  and the save has only the drain counted; every disc has the rows.
- `piney-game` `session::tests::quick_slots`: a slot filled over Items, used in
  play through TARGET, by OK and by Cancel, and unasked, to the last of the
  item and the line that tells of it; a cure cast, and refused without SP; a
  free slot's Triangle opens PERSONAL, and L2 changes the camera at a tap and
  not at a hold.
- `piney-game` `session::tests::protect_gauge`: a goblin's Protect told whole,
  worn and through a break, on three discs, and with the rule on the bar is all
  that is new on the frame
- `piney-game` `session::tests::reply_hints`: what comes of BlackRose's replies on
  every disc, and with the rule on one line of the chooser has another colour
  and nothing else on the frame, on three discs
- `piney-game` `desktop::tests::new_game_events_run_on_the_desktop`: a
  toy rule hears each `MailRead`, Helba's with its `MailId`.
- `desktop::openings::openings_match_the_game` runs with every rule off,
  against the game's own recording.
