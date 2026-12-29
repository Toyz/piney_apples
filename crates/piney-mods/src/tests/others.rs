//! Rules of mods that call each other and send each other word, and mods that
//! need another of some version.

use super::*;
use crate::again::InUse;
use crate::manifest::Version;

/// A mod `id` of one rule by that name, its manifest with `more` in it and its
/// rule's with `offers`.
fn put(f: &Folder, id: &str, [more, offers]: [&str; 2], ending: &str, script: &str) {
    let manifest = format!(
        "api = 1\nname = \"{id}\"\n{more}\n[[rule]]\nid = \"{id}\"\nname = \"{id}\"\nabout = \"a test's\"\non = false\nscript = \"s.{ending}\"\noffers = [{offers}]\n"
    );
    f.put(&format!("{id}/mod.toml"), &manifest).put(&format!("{id}/s.{ending}"), script);
}

/// A book with the rules `ids` on.
fn all_on(ids: &[&str]) -> Book {
    examples();
    let (mut book, mut config) = (Book::default(), Config::none_on());
    for id in ids {
        config.apply_line(&format!("rule {id} on")).unwrap();
    }
    book.configure(&config);
    book
}

/// What the rules have written, in order.
fn notes(b: &mut Book) -> Vec<String> {
    let text = |n| match n {
        Note::Text(text) => text,
        n => panic!("{n:?}"),
    };
    b.take_notes().into_iter().map(text).collect()
}

/// A bank: what is paid in is kept, noted and answered with all there is.
fn bank(ending: &str) -> &'static str {
    match ending {
        "lua" => {
            "function pay(n)
                if n < 0 then error('no debts') end
                this.saved = (this.saved or 0) + n
                note('paid ' .. n)
                deliver('paid', { title = 'The bank', from = 'The bank', text = 'Paid ' .. n .. '.' })
                return { left = this.saved, on = this.on }
            end"
        }
        _ => {
            "fn pay(n) {
                if n < 0 { throw \"no debts\"; }
                if this.saved == () { this.saved = 0; }
                this.saved += n;
                note(`paid ${n}`);
                deliver(\"paid\", #{ title: \"The bank\", from: \"The bank\", text: `Paid ${n}.` });
                #{ left: this.saved, on: this.on }
            }"
        }
    }
}

/// One who pays in twice, tries to take some out, and tells what came of it.
fn payer(ending: &str, bank: &str) -> String {
    match ending {
        "lua" => format!(
            "function desktop_entered(e)
                local one, two = call_rule('{bank}', 'pay', 5), call_rule('{bank}', 'pay', 2)
                local ok, why = pcall(call_rule, '{bank}', 'pay', -1)
                this.saved = {{ one = one, two = two.left, why = tostring(why), pays = offers('{bank}', 'pay'),
                    lends = offers('{bank}', 'lend') }}
                note('done')
            end"
        ),
        _ => format!(
            "fn desktop_entered(e) {{
                let one = call_rule(\"{bank}\", \"pay\", 5);
                let two = call_rule(\"{bank}\", \"pay\", 2);
                let why = \"\";
                try {{ call_rule(\"{bank}\", \"pay\", -1); }} catch (e) {{ why = `${{e}}`; }}
                this.saved = #{{ one: one, two: two.left, why: why, pays: offers(\"{bank}\", \"pay\"),
                    lends: offers(\"{bank}\", \"lend\") }};
                note(\"done\");
            }}"
        ),
    }
}

/// Each language calls a rule of each: the answer is there at once, what the
/// other does and keeps is its own, and a call that fails changes nothing.
#[test]
fn a_rule_calls_another() {
    for (by, to) in [("lua", "lua"), ("lua", "rhai"), ("rhai", "lua"), ("rhai", "rhai")] {
        let f = Folder::new();
        let [bank_id, payer_id] = ["bank", "payer"].map(|who| format!("{who}_{by}_{to}"));
        put(&f, &bank_id, ["", "\"pay\""], to, bank(to));
        put(&f, &payer_id, ["", ""], by, &payer(by, &bank_id));
        f.sound();
        let mut b = all_on(&[&bank_id, &payer_id]);
        assert_eq!(told(&mut b, &entered()), []);
        let kept = saved(&b, &payer_id);
        assert_eq!((&kept["one"], &kept["two"]), (&json!({ "left": 5, "on": true }), &json!(7)), "{by} to {to}");
        assert_eq!((&kept["pays"], &kept["lends"]), (&json!(true), &json!(false)));
        assert!(kept["why"].as_str().unwrap().contains("no debts"), "{by} to {to}: {kept}");
        assert_eq!(saved(&b, &bank_id), json!(7));
        assert_eq!(notes(&mut b), ["paid 5", "paid 2", "done"], "{by} to {to}");
        // One mail, the bank's: the second is the first, written anew.
        let mails = b.state(&bank_id).unwrap().mails();
        let text = |m: &piney_rules::mail::PortMail| (m.key.clone(), m.mail.lines.concat());
        assert_eq!(mails.iter().map(text).collect::<Vec<_>>(), [("paid".to_string(), "Paid 2.".to_string())]);
        assert!(b.state(&payer_id).unwrap().mails().is_empty());
    }
}

/// What the line `call` of a rule comes to, with `others` beside it and those
/// of `on` switched on: the first line of it, since where in the script it was
/// follows an error of Lua's.
fn comes_to(name: &str, others: &[(&str, &str)], on: &[&str], call: &str) -> String {
    let f = Folder::new();
    for (id, script) in others {
        put(&f, id, ["", "\"go\""], "lua", script);
    }
    put(&f, name, ["", "\"back\""], "lua", &format!("function back() end function desktop_entered(e) {call} end"));
    f.sound();
    let mut b = all_on(&[&[name], on].concat());
    told(&mut b, &entered());
    saved(&b, name).as_str().and_then(|said| said.lines().next()).unwrap_or("nothing").to_string()
}

#[test]
fn a_call_that_cannot_be_says_why() {
    let says =
        |id: &str, name: &str| format!("this.saved = tostring(select(2, pcall(call_rule, '{id}', '{name}', 1)))");
    let none = "function go() return 1 end";
    let why = comes_to("asks_1", &[], &[], &says("no_such_rule", "go"));
    assert!(why.ends_with("call_rule: there is no rule no_such_rule"), "{why}");
    let why = comes_to("asks_2", &[("asked_2", none)], &["asked_2"], &says("asked_2", "come"));
    assert!(why.ends_with("the rule asked_2 offers no come"), "{why}");
    let why = comes_to("asks_3", &[("asked_3", none)], &[], &says("asked_3", "go"));
    assert!(why.ends_with("the rule asked_3 is off"), "{why}");
    // It calls its caller, which is not done yet.
    let back = "function go() return call_rule('asks_4', 'back', 1) end";
    let why = comes_to("asks_4", &[("asked_4", back)], &["asked_4"], &says("asked_4", "go"));
    assert!(why.ends_with("the rule asks_4 is in the middle of something itself"), "{why}");
    let often = "for i = 1, 200 do local ok, why = pcall(call_rule, 'asked_5', 'go', 1)
        if not ok then this.saved = i .. ': ' .. tostring(why) return end end";
    let why = comes_to("asks_5", &[("asked_5", none)], &["asked_5"], often);
    assert!(why.starts_with("101: ") && why.ends_with("more than 100 calls to other rules at one hook"), "{why}");
    let ids: Vec<String> = (0..10).map(|n| format!("asked_deep_{n}")).collect();
    let deep = |n: usize| format!("function go() return call_rule('asked_deep_{}', 'go', 1) end", n + 1);
    let scripts: Vec<String> = (0..10).map(deep).collect();
    let all: Vec<(&str, &str)> = ids.iter().map(String::as_str).zip(scripts.iter().map(String::as_str)).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let why = comes_to("asks_6", &all, &ids, &says("asked_deep_0", "go"));
    assert!(why.ends_with("more than 8 calls in one another"), "{why}");
}

/// When the caller fails after its call, the called has done nothing either.
#[test]
fn a_caller_that_fails_has_called_nobody() {
    let f = Folder::new();
    put(&f, "bank_kept", ["", "\"pay\""], "lua", bank("lua"));
    put(
        &f,
        "payer_fails",
        ["", ""],
        "lua",
        "function desktop_entered(e) call_rule('bank_kept', 'pay', 5) if not e.first then error('no') end end",
    );
    f.sound();
    let mut b = all_on(&["bank_kept", "payer_fails"]);
    told(&mut b, &entered());
    let before = b.clone();
    assert_eq!(saved(&b, "bank_kept"), json!(5));
    told(&mut b, &Hook::DesktopEntered(DesktopEntered { first: false, areas: 0, ended: false }));
    assert_eq!(b, before);
}

/// Word goes to every rule that listens but the one it is from, in the order
/// it was sent, once the hook is over.
#[test]
fn rules_send_each_other_word() {
    let f = Folder::new();
    let hears =
        |id: &str| format!("function signal_sent(e) note('{id}: ' .. e.from .. ' ' .. e.name .. ' ' .. e.value.n) end");
    let sends = "function desktop_entered(e) signal('one', { n = 1 }) signal('two', { n = 2 }) note('sent') end ";
    put(&f, "word_a", ["", ""], "lua", &format!("{sends}{}", hears("a")));
    put(&f, "word_b", ["", ""], "lua", &hears("b"));
    put(&f, "word_c", ["", ""], "rhai", "fn signal_sent(e) { if e.name == \"one\" { signal(\"back\", #{ n: 3 }); } }");
    f.sound();
    let mut b = all_on(&["word_a", "word_b", "word_c"]);
    assert_eq!(told(&mut b, &entered()), []);
    let heard = ["sent", "b: word_a one 1", "b: word_a two 2", "a: word_c back 3", "b: word_c back 3"];
    assert_eq!(notes(&mut b), heard);
}

/// Two that answer each other for ever are stopped, and heard again at the
/// next hook.
#[test]
fn an_echo_dies_away() {
    let f = Folder::new();
    let echo = "function signal_sent(e) this.saved = (this.saved or 0) + 1 signal(e.name, e.value) end ";
    put(&f, "echo_a", ["", ""], "lua", &format!("{echo} function desktop_entered(e) signal('hey', nil) end"));
    put(&f, "echo_b", ["", ""], "lua", echo);
    f.sound();
    let mut b = all_on(&["echo_a", "echo_b"]);
    for n in 1..3 {
        told(&mut b, &entered());
        assert_eq!((saved(&b, "echo_a"), saved(&b, "echo_b")), (json!(16 * n), json!(16 * n)));
    }
}

#[test]
fn what_a_rule_offers_is_looked_at() {
    let fault = |offers: &str, ending: &str, script: &str| {
        let f = Folder::new();
        put(&f, "offers_a", ["", offers], ending, script);
        f.fault()
    };
    let none = "s.lua has no function pay of one value, which offers_a offers";
    assert_eq!(fault("\"pay\"", "lua", "function paid() end"), none);
    let two = "s.rhai has no function pay of one value, which offers_a offers";
    assert_eq!(fault("\"pay\"", "rhai", "fn pay(a, b) { a }"), two);
    let hooks = "mod.toml: offers_a cannot offer arrived, a hook's function";
    assert_eq!(fault("\"arrived\"", "lua", "function arrived(e) end"), hooks);
    let f = Folder::new();
    put(&f, "offers_b", ["", "\"pay\""], "lua", bank("lua"));
    assert!(f.sound()[0].rules[0].hooks.is_empty(), "no hook is asked of one that offers something");
}

#[test]
fn a_version_is_told_by_its_numbers() {
    let sorted = ["", "beta", "0.9", "1", "1.1.9", "v1.2-beta", "1.2.1", "1.10", "2"];
    let of = sorted.map(Version::of);
    assert!(of.is_sorted(), "{of:?}");
    assert_eq!((Version::of("1.2"), Version::of("")), (Version::of("1.2.0"), Version::of("0.0")));
}

#[test]
fn a_mod_needs_another_of_some_version() {
    let f = Folder::new();
    f.put("lib-old/mod.toml", "api = 1\nname = \"old\"\nversion = \"1.9\"\n").put("lib-old/a.lua", "return 1");
    f.put("lib-none/mod.toml", "api = 1\nname = \"none\"\n").put("lib-none/a.lua", "return 1");
    let script = "function desktop_entered(e) end";
    let needs = [
        ("need_a", "lib-old", None),
        ("need_b", "lib-old >= 1.9.0", None),
        ("need_c", "lib-old >= 1.10", Some("it needs the mod lib-old from version 1.10 on, and there is 1.9")),
        (
            "need_d",
            "lib-none>=1",
            Some("it needs the mod lib-none from version 1 on, and there is one that says no version"),
        ),
        ("need_e", "lib-gone >= 1", Some("it needs the mod lib-gone, which is not there or not loaded")),
    ];
    for (id, needs, _) in needs {
        put(&f, id, [&format!("needs = [\"{needs}\"]"), ""], "lua", script);
    }
    let mods = all_of(&f.0, false);
    let fault = |id: &str| mods.iter().find(|m| m.id == id).unwrap().fault.as_ref().map(ToString::to_string);
    for (id, needs, why) in needs {
        assert_eq!(fault(id).as_deref(), why, "{needs}");
    }
    for slip in ["lib = 1", "lib > 1", "lib >= one", "lib >= 1.", "lib >="] {
        let f = Folder::new();
        put(&f, "need_f", [&format!("needs = [\"{slip}\"]"), ""], "lua", script);
        assert!(f.fault().contains("is neither a mod's id nor one with a version"), "{slip}: {}", f.fault());
    }
}

/// A mod may need one the program brings, whose files are there for it; a
/// player's own by that id goes before it.
#[test]
fn a_mod_needs_one_the_program_brings() {
    let f = Folder::new();
    let script = "local names = require('@cheats/names') function desktop_entered(e) this.saved = type(names.of) end";
    put(&f, "need_cheats", ["needs = [\"cheats\"]", ""], "lua", script);
    let mut in_use = InUse::of(&f.sound());
    let mut b = all_on(&["need_cheats"]);
    told(&mut b, &entered());
    assert_eq!(saved(&b, "need_cheats"), json!("function"));
    assert_eq!(in_use.read(&f.0), Again { read: 0, faults: 0 }, "the very files it had");
    f.put("cheats/mod.toml", "api = 1\nname = \"cheats\"\n").put("cheats/other.lua", "return 1");
    put(&f, "need_cheats", ["needs = [\"cheats\"]", ""], "lua", &script.replace("need_cheats", "x"));
    let why = all_of(&f.0, false).into_iter().find_map(|m| m.fault).expect("a fault").to_string();
    assert!(why.contains("the mod has no @cheats/names"), "{why}");
}

/// The scripts on the page about all this do what it says, one with another.
#[test]
fn the_pages_scripts_work_together() {
    let page = include_str!("../../../../docs/port/mods-together.md");
    let scripts: Vec<&str> = page.split("```lua\n").skip(1).map(|s| s.split("```").next().unwrap()).collect();
    let [_, bank, sale, fells, hears] = scripts[..] else { panic!("{} scripts", scripts.len()) };
    let f = Folder::new();
    put(&f, "bank", ["", "\"put_in\""], "lua", bank);
    for (id, script) in [("page_sale", sale), ("page_fells", fells), ("page_hears", hears)] {
        put(&f, id, ["", ""], "lua", script);
    }
    f.sound();
    let mut b = all_on(&["bank", "page_sale", "page_fells", "page_hears"]);
    let sold = ItemSold { item: Carried { cat: 0, id: 1, count: 2 }, price: 500, gold: 500, at: None };
    for held in [50, 100] {
        assert_eq!(told(&mut b, &Hook::ItemSold(sold)), []);
        assert_eq!((notes(&mut b), saved(&b, "bank")), (vec![format!("The bank has {held}")], json!(held)));
    }
    let foe = Foe { boss: true, row: 6, ..Foe::default() };
    assert_eq!(told(&mut b, &Hook::FoeFelled(FoeFelled { foe, at: None })), []);
    assert_eq!(notes(&mut b), ["Well fought: 6"]);
    // With no bank there is no call.
    let mut b = all_on(&["page_sale"]);
    told(&mut b, &Hook::ItemSold(sold));
    assert!(notes(&mut b).is_empty());
}
