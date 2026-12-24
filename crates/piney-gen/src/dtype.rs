//! `Type(name)`: a struct as Infection's DWARF declares it, its members by
//! their own names in snake case, numbers as numbers, fixed arrays as
//! `[T; n]`, nested structs as their own, `char *` as optional text and
//! any other pointer as the address it holds. An override replaces a
//! member's layout (dotted for a nested one).

use std::rc::Rc;

use crate::context::Gen;
use crate::dwarf::{self, AT_BIT_OFFSET, AT_BIT_SIZE, AT_BYTE_SIZE, Dwarf, TAG_MEMBER, TAG_TYPEDEF, Ty};
use crate::elf::Elf;
use crate::layout::{Layout, Num, StructDef};
use crate::volume::Volume;

/// A struct's name and its overrides' keys.
pub(crate) type TypeKey = (String, Vec<String>);

impl Gen {
    /// The DWARF the tables' types are laid out from: Infection's, or the
    /// first Japanese volume's named when no American disc is. They
    /// declare the types the tables use alike (`japan`'s tests).
    pub fn dwarf(&self) -> Result<Rc<Dwarf>, String> {
        let given = |v: &Volume| self.disc(*v).is_some();
        let v = if Volume::AMERICAN.iter().any(given) {
            Volume::Inf
        } else {
            [Volume::InfJp, Volume::MutJp, Volume::OutJp].into_iter().find(given).unwrap_or(Volume::Inf)
        };
        self.dwarf_of(v).map_err(|e| format!("{e} ({v}'s disc is needed for the tables' layouts)"))
    }

    /// A volume's own DWARF ([`crate::volume::named`]), read once.
    pub fn dwarf_of(&self, v: Volume) -> Result<Rc<Dwarf>, String> {
        self.dwarf.try_get(v, || {
            let exe = v.executable();
            Ok(Rc::new(Dwarf::read(&Elf::parse(self.read(v, exe)?, exe)?)?))
        })
    }

    /// The DWARF [`Gen::groups`] read before it laid out a type.
    fn read_dwarf(&self) -> Rc<Dwarf> {
        self.dwarf().unwrap_or_else(|e| panic!("{e}: Gen::groups reads the DWARF first"))
    }
}

/// Member names that are Rust keywords, and what the port calls them.
fn keyword(s: &str) -> Option<&'static str> {
    Some(match s {
        "type" => "kind",
        "ref" => "reference",
        "match" => "matched",
        "move" => "moves",
        "self" => "this",
        "fn" => "func",
        "use" => "used",
        "loop" => "looped",
        "box" => "boxed",
        "static" => "fixed",
        _ => return None,
    })
}

/// battleAbility -> battle_ability, maxHP -> max_hp.
pub fn snake(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut a = String::new();
    let mut i = 0;
    while i < c.len() {
        if i + 1 < c.len() && (c[i].is_ascii_lowercase() || c[i].is_ascii_digit()) && c[i + 1].is_ascii_uppercase() {
            a.push(c[i]);
            a.push('_');
            a.push(c[i + 1]);
            i += 2;
        } else {
            a.push(c[i]);
            i += 1;
        }
    }
    let c: Vec<char> = a.chars().collect();
    let mut b = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_uppercase() {
            let mut j = i;
            while j < c.len() && c[j].is_ascii_uppercase() {
                j += 1;
            }
            if j - i >= 2 && j < c.len() && c[j].is_ascii_lowercase() {
                b.extend(&c[i..j - 1]);
                b.push('_');
                b.push(c[j - 1]);
                b.push(c[j]);
                i = j + 1;
            } else {
                b.extend(&c[i..j]);
                i = j;
            }
        } else {
            b.push(c[i]);
            i += 1;
        }
    }
    let b = b.to_lowercase();
    keyword(&b).map_or(b, str::to_string)
}

/// ccSpcParamData -> SpcParamData, FOOD_PARAM -> FoodParam.
pub fn rust_type_name(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    if !name.chars().any(|c| c.is_ascii_lowercase()) {
        return name
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|w| w[..1].to_string() + &w[1..].to_ascii_lowercase())
            .collect();
    }
    if name.starts_with("cc") && c.get(2).is_some_and(|c| c.is_uppercase()) {
        name[2..].to_string()
    } else {
        let mut s = c[0].to_uppercase().collect::<String>();
        s.extend(&c[1..]);
        s
    }
}

pub type Overrides = Vec<(String, Layout)>;

impl Gen {
    /// Infection's `struct name` laid out from its DWARF, the members `over`
    /// names laid out as given; once a run for each name and override set.
    pub fn ty(&self, name: &str, over: &[(String, Layout)]) -> Layout {
        self.ty_doc(name, over, None)
    }

    /// [`Gen::ty`] with its own doc comment.
    pub fn ty_doc(&self, name: &str, over: &[(String, Layout)], doc: Option<&str>) -> Layout {
        let mut keys: Vec<String> = over.iter().map(|(k, _)| k.clone()).collect();
        keys.sort();
        Layout::Struct(self.types.get((name.to_string(), keys), || struct_def(self, name, over, doc)))
    }
}

/// Types the first Japanese volume declares by another name, laid out as
/// Infection's: Infection's name, then its.
pub(crate) const OLDER_NAMES: [(&str, &str); 1] = [("ccEffThunderData", "ThunderData")];

/// [`Gen::ty_doc`]'s struct, read from the DWARF.
fn struct_def(cx: &Gen, name: &str, over: &[(String, Layout)], doc: Option<&str>) -> Rc<StructDef> {
    // A name or a layout the DWARF does not have is the manifest's mistake.
    let dw = &*cx.read_dwarf();
    let declared = |name: &str| dw.aggregates(name).first().copied();
    let older = || OLDER_NAMES.iter().find(|n| n.0 == name).and_then(|n| declared(n.1));
    let Some(d) = declared(name).or_else(older) else { panic!("no DWARF type {name}") };
    let d = dw.die(d);
    let lay = |t: &Ty, path: &str| layout(cx, dw, name, over, t, path);
    let mut fields = Vec::new();
    for &c in &d.children {
        let c = dw.die(c);
        if c.tag != TAG_MEMBER {
            continue;
        }
        let off = dwarf::member_offset(c).unwrap_or_else(|| panic!("{name}: a member without an offset"));
        let cname = c.name().unwrap_or_default();
        let t = dw.type_of(c).unwrap_or(Ty::Unknown);
        let mut l = lay(&t, cname);
        if let (Some(width), Layout::Num(num)) = (c.num(AT_BIT_SIZE), &l) {
            l = Layout::Bits { num: *num, shift: c.num(AT_BIT_OFFSET).unwrap_or(0) as u32, width: width as u32 };
        }
        fields.push((snake(cname), off, l));
    }
    let size = d
        .num(AT_BYTE_SIZE)
        .map(|v| v as u32)
        .filter(|&v| v != 0)
        .unwrap_or_else(|| fields.iter().map(|(_, off, l)| off + l.size().unwrap_or(4)).max().unwrap_or(0));
    Rc::new(StructDef {
        name: rust_type_name(name),
        size,
        fields,
        doc: doc.map_or_else(|| format!("`{name}` (Infection's DWARF)."), str::to_string),
        memory: true,
    })
}

fn layout(cx: &Gen, dw: &Dwarf, name: &str, over: &[(String, Layout)], t: &Ty, path: &str) -> Layout {
    if let Some((_, l)) = over.iter().find(|(k, _)| k == path) {
        return l.clone();
    }
    match t {
        Ty::Fund(ft) => match dwarf::fund_name(*ft) {
            "char" | "signed char" => Layout::Num(Num::I8),
            "unsigned char" | "bool" => Layout::Num(Num::U8),
            "short" => Layout::Num(Num::I16),
            "unsigned short" => Layout::Num(Num::U16),
            "int" => Layout::Num(Num::I32),
            "unsigned int" => Layout::Num(Num::U32),
            "float" => Layout::Float,
            other => panic!("{name}.{path}: no layout for {other}"),
        },
        Ty::Named(i) => {
            let sub = dw.die(*i);
            if sub.tag == TAG_TYPEDEF {
                let t = dw.type_of(sub).unwrap_or(Ty::Unknown);
                return layout(cx, dw, name, over, &t, path);
            }
            let prefix = format!("{path}.");
            let inner: Overrides = over
                .iter()
                .filter_map(|(k, v)| k.strip_prefix(&prefix).map(|rest| (rest.to_string(), v.clone())))
                .collect();
            cx.ty(sub.name().unwrap_or_default(), &inner)
        }
        Ty::Array(n, inner) => Layout::Fixed {
            inner: Box::new(layout(cx, dw, name, over, inner, path)),
            n: n.unwrap_or_else(|| panic!("{name}.{path}: an array without a bound")) as usize,
            empty: None,
        },
        Ty::Ptr(inner) => match **inner {
            Ty::Fund(ft) if matches!(dwarf::fund_name(ft), "char" | "signed char" | "unsigned char") => {
                Layout::Opt(Box::new(Layout::CStr))
            }
            _ => Layout::Num(Num::U32),
        },
        Ty::Cv(inner) => layout(cx, dw, name, over, inner, path),
        other => panic!("{name}.{path}: no layout for {other:?}"),
    }
}
