---
number: 862
title: Mods that find each other, call each other and send word to each other
date: 2026-12-28
area: script
files: crates/piney-rules/src/others.rs, crates/piney-rules/src/book.rs, crates/piney-mods/src/questions.rs, crates/piney-mods/src/script.rs, crates/piney-mods/src/manifest.rs, crates/piney-mods/src/tests/others.rs, docs/port/mods-together.md
---

# 862. Mods that find each other, call each other and send word to each other

Mods find each other, call each other's functions and send each other word
([mods-together.md](../docs/port/mods-together.md)). Until now `needs` in a mod's manifest saw to the
order they are loaded in, and a script knew nothing of any other: a mod that keeps a bank
could be of no use to one that wants to pay into it.

## A call

A rule says which functions of its script are for others, `offers = ["put_in"]`, and any other calls
one by the rule's id and the function's name, Lua from Rhai too: `call_rule("bank", "put_in", 5)`.
The answer is there at once.

A rule at its hook is handed its own state, and what it does is a list that is carried out when it is
done. A call keeps to that. The called rule runs on a copy of its state
([[crates/piney-rules/src/others.rs#Others]]), and what it did and what its state became is put among the
caller's own actions, under the called rule's name (`Action::As`). So a mail it sends is its own and
its mark is its own, all of it comes in the order it was asked for, and a caller that fails after
its call has called nobody. A second call at the same hook finds the state the first left.

Two that call each other would have two copies of one state under way: a rule in the middle of a call is
not called again, with an error that says so. Eight calls in one another and a hundred at a hook
are the most.

## Word to whoever listens

`signal("boss-felled", { row = 12 })` is for the case where the sender does not know who wants it. It
comes to every listening rule but the sender's own as the hook `signal_sent`, after the hook it was
sent at is over, in the order they were sent. Two that answer each other for ever are cut off at 32 signals for
one hook, with a line in the log.

## Versions

`needs = ["bank >= 1.2"]` asks for a version, and where the bank there is older the mod is not loaded and the
Mods page says which it needs and which there is. The parts of a version are compared as numbers, so that
1.10 is later than 1.9. A player's mod may need one of those the program brings, which were left out of the
search before.

`mods()` has the mods in use by their ids, `rules()` has what each rule offers, and `offers(rule, name)` says whether it can
be called now. That is for a mod that does more where another is there and works without it.

The tests of `piney_mods::tests::others` call in all four pairs of the two languages, and have every
refusal by its words; `tests/which_mods.rs` reads a mods folder again while it is in use, in a process of its own.

**Still unknown:** nothing.
