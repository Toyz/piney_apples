//! A script's own menus: `menu` and `add_row` take one table each, a row of
//! which is a text or a table.

use piney_rules::menu::{Menu, Row};
use piney_rules::{Action, Json};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

/// The rows a menu may have.
const ROWS: usize = 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    name: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    rows: Vec<Value>,
    #[serde(default)]
    select: Value,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Given {
    text: String,
    right: String,
    help: String,
    icon: Option<i32>,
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
    Ok(Row { text: g.text, right: g.right, help: g.help, icon: g.icon, grey: g.grey, value: Json::from(&value) })
}

pub(crate) fn menu(given: Value) -> Result<Action, Error> {
    let (a,): (Asked,) = serde_json::from_value(given)?;
    if a.rows.len() > ROWS {
        return Err(Error::custom(format!("{} rows: a menu has at most {ROWS}", a.rows.len())));
    }
    let rows: Vec<Row> = a.rows.into_iter().map(row).collect::<Result<_, _>>()?;
    if rows.is_empty() && a.text.is_empty() {
        return Err(Error::custom("neither rows nor a text"));
    }
    let title = a.title.to_uppercase();
    Ok(Action::Menu(Menu { name: a.name, title, text: a.text, rows, select: Json::from(&a.select) }))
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
        let rows = json!(["Yes", { "text": "No", "grey": true, "value": 2, "icon": 10 }]);
        let given = json!([{ "name": "ask", "title": "Well", "rows": rows, "select": 2 }]);
        let Ok(Action::Menu(m)) = menu(given) else { panic!() };
        assert_eq!((m.name.as_str(), m.title.as_str(), m.rows.len()), ("ask", "WELL", 2));
        assert_eq!((m.rows[0].value.text(), m.rows[1].value.text()), ("\"Yes\"", "2"));
        assert_eq!((m.rows[1].grey, m.rows[1].icon, &m.select), (true, Some(10), &m.rows[1].value));
    }

    #[test]
    fn a_menu_says_what_it_lacks() {
        let why = |v: Value| menu(json!([v])).unwrap_err().to_string();
        assert_eq!(why(json!({ "name": "a" })), "neither rows nor a text");
        assert_eq!(why(json!({ "name": "a", "rows": [{ "help": "?" }] })), "a row with no text");
        assert!(why(json!({ "name": "a", "row": [] })).contains("unknown field `row`"));
        assert!(menu(json!([{ "name": "a", "text": "Only this." }])).is_ok());
    }
}
