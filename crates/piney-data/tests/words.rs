//! Texts said in other words as a table is read (`piney_data::words`): each
//! kind of mark, where its text is, and how many lines it may have.

use std::sync::{Arc, Mutex};

use piney_data::store::{Load, Reader, Store, to_bytes};
use piney_data::words::{Place, Room, Words};

#[derive(Clone, Copy, Debug, PartialEq, Load, Store)]
struct Item {
    #[store(text)]
    name: Option<&'static str>,
    file: &'static str,
    #[store(lines = 3)]
    help: &'static [&'static str],
    price: i32,
}

#[derive(Clone, Debug, PartialEq, Load, Store)]
struct Shop {
    #[store(text)]
    buttons: [&'static str; 2],
    #[store(text)]
    tabs: &'static [Option<&'static str>],
    items: &'static [Item],
    #[store(lines)]
    questions: &'static [&'static [&'static str]],
    #[store(page)]
    letter: &'static [&'static str],
}

fn shop() -> Shop {
    Shop {
        buttons: ["Buy", "Sell"],
        tabs: &[Some("Food"), None, Some("")],
        items: &[
            Item { name: Some("Apple"), file: "apple", help: &["Red."], price: 3 },
            Item { name: None, file: "Buy", help: &["", ""], price: 0 },
        ],
        questions: &[&["Buy it", "now?", ""], &["Go?"]],
        letter: &["Dear", "", "you", ""],
    }
}

/// Answers by the text, and what was asked.
struct Said {
    answers: &'static [(&'static str, &'static str)],
    asked: Mutex<Vec<(String, Room, String)>>,
}

impl Words for Said {
    fn say(&self, place: &Place, room: Room, text: &str) -> Option<String> {
        self.asked.lock().unwrap().push((place.to_string(), room, text.into()));
        self.answers.iter().find(|a| a.0 == text).map(|a| a.1.into())
    }
}

fn read(answers: &'static [(&'static str, &'static str)]) -> (Shop, Vec<(String, Room, String)>) {
    let said = Arc::new(Said { answers, asked: Mutex::default() });
    let mut r = Reader::new(to_bytes(&shop()).leak(), "a shop").in_words("shop", Some(said.clone()));
    let read = Shop::load(&mut r).unwrap();
    assert!(r.done());
    let asked = std::mem::take(&mut *said.asked.lock().unwrap());
    (read, asked)
}

/// Every marked text is asked about once, by its place; a name of a file and
/// an empty text are not. Without an answer all stays.
#[test]
fn each_text_is_asked_about_where_it_is() {
    let (read, asked) = read(&[]);
    assert_eq!(read, shop());
    let asked: Vec<_> = asked.iter().map(|(p, r, t)| (p.as_str(), *r, t.as_str())).collect();
    assert_eq!(
        asked,
        [
            ("shop.buttons.0", Room::Line, "Buy"),
            ("shop.buttons.1", Room::Line, "Sell"),
            ("shop.tabs.0", Room::Line, "Food"),
            ("shop.items.0.name", Room::Line, "Apple"),
            ("shop.items.0.help", Room::Lines(3), "Red."),
            ("shop.questions.0", Room::Lines(3), "Buy it\nnow?"),
            ("shop.questions.1", Room::Lines(1), "Go?"),
            ("shop.letter", Room::Page, "Dear\n\nyou\n"),
        ]
    );
}

/// A line stays one, a window's lines are as many as it has room for and no
/// fewer than the game's, a page's as many as they are.
#[test]
fn an_answer_has_the_lines_there_is_room_for() {
    let (read, _) = read(&[
        ("Buy", "Kaufen\nnow"),
        ("Food", "Essen"),
        ("Red.", "Rot.\nUnd\nrund.\nSehr."),
        ("Buy it\nnow?", "Kaufen?"),
        ("Go?", "Los\ngeht's?"),
        ("Dear\n\nyou\n", "Du"),
    ]);
    assert_eq!(read.buttons, ["Kaufen", "Sell"]);
    assert_eq!(read.tabs, [Some("Essen"), None, Some("")]);
    assert_eq!(read.items[0].help, ["Rot.", "Und", "rund."]);
    assert_eq!(read.items[1], shop().items[1]);
    assert_eq!(read.questions, [&["Kaufen?", "", ""][..], &["Los"]]);
    assert_eq!(read.letter, ["Du"]);
}
