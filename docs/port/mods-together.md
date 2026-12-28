---
title: Mods that know of each other
status: solid
volumes: all
covers: piney_rules::Others, piney_rules (Rule::offers, Rule::answer), piney_rules::hook (SignalSent), piney_rules::action (Signal, As), piney_mods questions mods, offers and call_rule, piney_mods function signal, piney_mods::manifest (Need, Version), a rule's offers and a mod's needs in mod.toml
worklog: 862
---

# Mods that know of each other

A mod can [need another](#needing-another), see [which there are](#which-there-are),
[call a function](#calling-another) of another's rule and have its answer at once, and
[send word](#sending-word) to whoever listens. Everything here is the same in Lua and
Rhai, and from one to the other.

## Needing another

```toml
needs = ["bank", "words-library >= 1.2"]
after = ["peddler"]
```

`needs` has the ids of the mods this one does not work without. It is loaded after them,
and where one is missing, switched off or has a fault it is not loaded and the Mods page
says why. With `>=` the other's `version` is that or a later one: versions are told apart
by their numbers, so 1.10 is later than 1.9 and 1.2.0 is 1.2. A mod that says no version
is earlier than any.

A mod the port brings itself (`cheats`, `cutscene-models`, `lia-fail`) can be needed
like any.

A mod that only does more where another is there puts it in `after` instead, and asks.

## Which there are

`mods()` is a table of the mods in use by their ids, the port's own among them:

```lua
function arrived(e)
    local peddler = mods()["peddler"]
    if peddler then note("With " .. peddler.name .. " " .. peddler.version) end
end
```

Each has its `name`, its `version` (an empty text when it says none) and its `rules`,
a list of their ids. `rules()` has more of each rule: whether it is on, how it is set, and
what it `offers`.

## Calling another

A rule says in its manifest which functions of its script are for others:

```toml
[[rule]]
id = "bank"
name = "The bank"
about = "Keeps Kite's gold for him."
script = "bank.lua"
offers = ["put_in"]
```

```lua
-- bank.lua
function put_in(gold)
    if gold <= 0 then error("nothing to put in") end
    this.saved = (this.saved or 0) + gold
    give_gold(-gold)
    return { held = this.saved }
end
```

Such a function takes one value, a table where there is more to say, and gives one back.
Another rule calls it by the rule's id and the function's name:

```lua
-- Another mod's: a tenth of what a sale brings is put by.
function item_sold(e)
    if not offers("bank", "put_in") then return end
    local tenth = e.gold // 10
    if tenth > 0 then
        local answer = call_rule("bank", "put_in", tenth)
        note("The bank has " .. answer.held)
    end
end
```

- **`offers(rule, name)`** is whether the rule is there, is on and offers that. Call it
  first, unless the mod is among your `needs`: `call_rule` for one that is not there is a
  fault, as is one to a rule that is off.
- **`call_rule(rule, name, given)`** gives the answer at once, `nil` or `()` for a function
  that gives none. `given` is `nil` or `()` when there is nothing to say.
- In the function `this` is the called rule's own: its settings, `this.saved` and
  `this.run`. What it does is done as its own, after what the caller has asked for until
  then: a mail is from it, a mark it puts is its own.
- Values are copied both ways. Neither has the other's tables in its hands.
- When the function fails, the call is the caller's fault: caught with `pcall` in Lua or
  `try` in Rhai, or the caller's own call ends there and does nothing. Then the called has
  done nothing either.
- What it sees is what the caller sees: the save as it was when the hook began. Only its own
  `this` has what earlier calls at the same hook left.

A rule cannot be called while it is in the middle of a call itself, so two cannot call each
other round and round. Calls go eight deep, and a hook's function comes to a hundred at most,
those of the called with them.

A rule may have functions for others and no hook at all.

## Sending word

`signal(name, value)` tells every rule that listens, whoever they are. The sender knows of
none of them and has no answer:

```lua
function foe_felled(e)
    if e.foe.boss then signal("boss-felled", { row = e.foe.row }) end
end
```

```lua
function signal_sent(e)
    if e.name == "boss-felled" then note("Well fought: " .. e.value.row) end
end
```

`signal_sent` has `from`, the id of the rule that sent it, `name` and `value`. Every rule that
is on and has the function is told, but not the sender, in the order the word was sent and once
the hook that sent it is over. Begin the name with what is yours (`bank-robbed`): it is
everybody's.

Word sent in answer to word is told on too, 32 at one hook at the most; those after are left
out, and the log says so.

## For the port

`Rule::offers` and `Rule::answer` are the trait's, so a bundled rule can have functions for
mods as well. At a hook the book (`Book::told_to`) hands each rule the states of all that offer
something (`Others`). A call works on those copies, and what it did goes among the caller's
actions as one, `Action::As`, which holds the called rule's state then and its actions. So a
call and its caller are done together or not at all, and in the order they were asked for.
`Action::Signal` is kept by the book until the hook's rules have been told, then told as
`Hook::SignalSent` (`Book::told`).

`crates/piney-mods/src/tests/others.rs` has each language call a rule of each, the calls that
cannot be, and word that goes round for ever; `tests/which_mods.rs` which mods there are,
before and after they are read again.
