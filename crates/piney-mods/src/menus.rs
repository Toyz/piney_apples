//! A script's own menus: `menu` and `add_row` take one table each, a row of
//! which is a text or a table; `say` is a menu of someone speaking alone.

use piney_rules::menu::{Icon, Menu, Row, Speech};
use piney_rules::{Action, Json};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

/// The rows a menu may have.
const ROWS: usize = 256;

/// The texts someone may say at once.
const SAYS: usize = 64;

/// What someone says: one text, or a list of them.
#[derive(Deserialize)]
#[serde(untagged, expecting = "what is said is a text or a list of texts")]
pub(crate) enum Says {
    One(String),
    All(Vec<String>),
}

impl Default for Says {
    fn default() -> Says {
        Says::All(Vec::new())
    }
}

impl Says {
    pub(crate) fn texts(self) -> Result<Vec<String>, Error> {
        match self {
            Says::One(text) => Ok(vec![text]),
            Says::All(all) if all.len() > SAYS => {
                Err(Error::custom(format!("{} texts: at most {SAYS} are said at once", all.len())))
            }
            Says::All(all) => Ok(all),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    name: String,
    #[serde(default)]
    speaker: String,
    #[serde(default)]
    says: Says,
    #[serde(default)]
    title: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    rows: Vec<Value>,
    #[serde(default)]
    select: Value,
}

/// A picture beside a line as a script names it: an item's category, or a
/// picture of the mod's own.
#[derive(Deserialize)]
#[serde(untagged, expecting = "a picture is an item's category or a name")]
pub(crate) enum Picked {
    Item(i32),
    Picture(String),
}

impl Picked {
    pub fn icon(self) -> Result<Icon, Error> {
        match self {
            Picked::Item(category @ 0..=15) => Ok(Icon::Item(category)),
            Picked::Item(n) => Err(Error::custom(format!("no category {n}: they are 0 to 15"))),
            Picked::Picture(name) => Ok(Icon::Picture(name)),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Given {
    text: String,
    right: String,
    help: String,
    icon: Option<Picked>,
    #[serde(alias = "gray")]
    grey: bool,
    value: Value,
}

/// A row given as its text alone, or as a table. Its value is its text where
/// it has none.
fn row(given: Value) -> Result<Row, Error> {
    let g = match given {
        Value::String(text) => Given { text, ..Given::default() },
        table => serde_json::from_value(table)?,
    };
    if g.text.is_empty() {
        return Err(Error::custom("a row with no text"));
    }
    let value = if g.value.is_null() { Value::from(g.text.as_str()) } else { g.value };
    Ok(Row {
        text: g.text,
        right: g.right,
        help: g.help,
        icon: g.icon.map(Picked::icon).transpose()?,
        grey: g.grey,
        value: Json::from(&value),
    })
}

pub(crate) fn menu(given: Value) -> Result<Action, Error> {
    let (a,): (Asked,) = serde_json::from_value(given)?;
    if a.rows.len() > ROWS {
        return Err(Error::custom(format!("{} rows: a menu has at most {ROWS}", a.rows.len())));
    }
    let rows: Vec<Row> = a.rows.into_iter().map(row).collect::<Result<_, _>>()?;
    let title = a.title.to_uppercase();
    let speech = Speech { speaker: a.speaker, says: a.says.texts()? };
    let select = Json::from(&a.select);
    Ok(Action::Menu(Menu { name: a.name, title, text: a.text, rows, select, speech, ..Menu::default() }))
}

pub(crate) fn say(given: Value) -> Result<Action, Error> {
    let (speaker, says): (String, Says) = serde_json::from_value(given)?;
    let says = says.texts()?;
    if says.is_empty() {
        return Err(Error::custom("nothing to say"));
    }
    Ok(Action::Menu(Menu { speech: Speech { speaker, says }, ..Menu::default() }))
}

pub(crate) fn add_row(given: Value) -> Result<Action, Error> {
    let (given,): (Value,) = serde_json::from_value(given)?;
    row(given).map(Action::AddRow)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_row_is_a_text_or_a_table() {
        let rows =
            json!(["Yes", { "text": "No", "grey": true, "value": 2, "icon": 10 }, { "text": "?", "icon": "sage" }]);
        let given = json!([{ "name": "ask", "title": "Well", "rows": rows, "select": 2 }]);
        let Ok(Action::Menu(m)) = menu(given) else { panic!() };
        assert_eq!((m.name.as_str(), m.title.as_str(), m.rows.len()), ("ask", "WELL", 3));
        assert_eq!((m.rows[0].value.text(), m.rows[1].value.text()), ("\"Yes\"", "2"));
        assert_eq!((m.rows[1].grey, &m.rows[1].icon, &m.select), (true, &Some(Icon::Item(10)), &m.rows[1].value));
        assert_eq!(m.rows[2].icon, Some(Icon::Picture("sage".into())));
    }

    #[test]
    fn a_menu_says_what_it_lacks() {
        let why = |v: Value| menu(json!([v])).unwrap_err().to_string();
        assert_eq!(why(json!({ "name": "a", "rows": [{ "help": "?" }] })), "a row with no text");
        assert!(why(json!({ "name": "a", "row": [] })).contains("unknown field `row`"));
        let icon = |v: Value| why(json!({ "name": "a", "rows": [{ "text": "b", "icon": v }] }));
        assert_eq!(icon(json!(16)), "no category 16: they are 0 to 15");
        assert_eq!(icon(json!([])), "a picture is an item's category or a name");
        assert!(menu(json!([{ "name": "a", "text": "Only this." }])).is_ok());
        let said = |v: Value| say(json!(["Rena", v])).unwrap_err().to_string();
        assert_eq!(said(json!([])), "nothing to say");
        assert_eq!(said(json!(3)), "what is said is a text or a list of texts");
        assert_eq!(said(json!(vec!["a"; 65])), "65 texts: at most 64 are said at once");
    }

    #[test]
    fn someone_speaks_alone_or_before_a_list() {
        let speech = |a: Result<Action, Error>| match a.unwrap() {
            Action::Menu(m) => (m.name, m.speech.speaker, m.speech.says),
            a => panic!("{a:?}"),
        };
        let one = ("".to_string(), "Rena".to_string(), vec!["Hi.".to_string()]);
        assert_eq!(speech(say(json!(["Rena", "Hi."]))), one);
        let asked = json!([{ "name": "ask", "speaker": "Rena", "says": ["Hi.", "Well?"], "rows": ["Yes"] }]);
        assert_eq!(speech(menu(asked)), ("ask".into(), one.1, vec!["Hi.".into(), "Well?".into()]));
    }
}
