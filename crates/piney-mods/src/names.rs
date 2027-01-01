//! What a script has at hand, written for an editor (docs/port/mods.md, "In an
//! editor"): a file the Lua language server reads, with every function, what
//! the `e` of each hook has and what `this` is. The words are those of the
//! page's own tables; the names in an `e` are asked of the hook itself.

use std::fmt::Write as _;

use piney_rules::HookKind;

const PAGE: &str = include_str!("../../../docs/port/mods.md");

/// What is not in the page's tables.
const REST: &str = include_str!("begun/names.lua");

/// The names as the Lua language server reads them.
pub(crate) fn lua() -> String {
    let mut out = REST.to_string();
    let hooks = rows("The hooks");
    for hook in HookKind::ALL {
        let name = hook.name();
        let Some([_, when, has]) = hooks.iter().find(|r| r[0].trim_matches('`') == name) else { continue };
        let _ = write!(out, "\n---{when}\n---\n---{has}\n---@class (exact) {hook:?}\n");
        for field in hook.fields() {
            let _ = writeln!(out, "---@field {field} any");
        }
        let _ = write!(out, "\n---{when}\n---@type fun(e: {hook:?})\n{name} = nil\n");
    }
    let actions = rows("The actions");
    // A row with no function goes on with the one before it.
    for of in actions.chunk_by(|_, next: &[String; 3]| !next[0].starts_with('`')) {
        let about = of.iter().map(|[_, at, does]| match &at[..] {
            "anywhere" => format!("Anywhere: {does}"),
            at => format!("At {at}: {does}"),
        });
        let about: Vec<_> = about.collect();
        out += &Function::signed(&of[0][0]).written(&about.join("\n---\n---"), "");
    }
    for [signed, answer] in rows("What a script can ask") {
        out += &Function::signed(&signed).written(&answer, "---@return any\n");
    }
    out
}

/// The rows of the page's table under the heading `title`, but its first, each
/// cell without its links.
fn rows<const N: usize>(title: &str) -> Vec<[String; N]> {
    let part = PAGE.split("\n## ").find_map(|part| part.strip_prefix(title)).unwrap_or_default();
    let row = |l: &str| {
        let cells: Vec<_> = l.strip_prefix("| ")?.strip_suffix(" |")?.split(" | ").map(unlinked).collect();
        cells.try_into().ok()
    };
    part.lines().filter_map(row).skip(1).filter(|r: &[String; N]| !r[0].starts_with("---")).collect()
}

/// `[words](page)` as its words alone.
fn unlinked(cell: &str) -> String {
    let (mut out, mut rest) = (String::new(), cell);
    while let Some((before, link)) = rest.split_once('[')
        && let Some((words, target)) = link.split_once("](")
        && let Some((_, after)) = target.split_once(')')
    {
        out += before;
        out += words;
        rest = after;
    }
    out + rest
}

/// A function as the page writes it, `put_foe(foe, place)`.
pub(crate) struct Function<'a> {
    signed: &'a str,
    pub name: &'a str,
    /// What it takes; one the page writes in braces has no name there.
    pub takes: Vec<&'a str>,
}

impl Function<'_> {
    fn signed(signed: &str) -> Function<'_> {
        let signed = signed.trim_matches('`');
        let (name, given) = signed.split_at(signed.find(['(', '{']).unwrap_or(signed.len()));
        let given = given.strip_prefix('(').and_then(|g| g.strip_suffix(')')).unwrap_or(given);
        let mut deep = 0;
        let apart = |c: char| {
            deep += i32::from(c == '{') - i32::from(c == '}');
            c == ',' && deep == 0
        };
        let mut takes: Vec<_> = given.split(apart).map(str::trim).filter(|t| !t.is_empty()).collect();
        takes.iter_mut().filter(|t| t.starts_with('{')).for_each(|t| *t = "with");
        Function { signed, name, takes }
    }

    /// It with the words `about` it and what it `gives` back.
    fn written(&self, about: &str, gives: &str) -> String {
        let Function { signed, name, takes } = self;
        let kinds: String = takes.iter().map(|t| format!("---@param {t} {}\n", self.kind(t))).collect();
        format!("\n---`{signed}`\n---\n---{about}\n{kinds}{gives}function {name}({}) end\n", takes.join(", "))
    }

    /// What kind of value `takes` is, by its name: the page has one name for
    /// one thing.
    fn kind(&self, takes: &str) -> &'static str {
        match takes {
            // A person of the mod's own too.
            "member" if self.name == "position" => "any",
            // A number too.
            "key" if self.name == "random_for" => "any",
            "a" | "b" | "c" | "cat" | "count" | "dx" | "dy" | "from" | "handle" | "hp" | "i" | "id" | "kind"
            | "kinds" | "member" | "n" | "sp" | "to" | "within"
                if self.name != "switch_rule" && self.name != "set_rule" =>
            {
                "number"
            }
            "button" | "class" | "drawn" | "id" | "key" | "name" | "rule" | "shape" | "speaker" | "stat" | "text"
            | "who" => "string",
            "gone" | "on" => "boolean",
            _ => "any",
        }
    }
}
