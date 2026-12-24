//! Answers `tools/test_chat_msg_rs.py`: the chat balloons
//! (`piney_fieldui::chat_msg::ChatMsg`, `ccChatMsg`). One request a line
//! (numbers in hex), one JSON line back: `open WHO TEXT-HEX` (OpenChat),
//! `close` (CloseChat) and `disp STILL PLAYER [WHO LISTED ON X Y]...`
//! (Disp(still) with the speakers where they are: the slots, the window's
//! cells and the texts). The one argument is the disc's `volumeNum` (1-4),
//! whose glyphs the texts are measured with.

use std::io::BufRead;

use piney_data::volume::Volume;
use piney_desktop::draw::kanji::{Fonts, Names};
use piney_fieldui::chat_msg::{ChatAt, ChatMsg};
use piney_fieldui::ctrl::Draw;
use piney_probe::{Arg, Command, Error, HexBytes, Radix, Words};

/// A speaker where it is: `WHO LISTED ON X Y` (no place when ON is 0).
struct Speaker(ChatAt);

impl Arg for Speaker {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Speaker, Error> {
        let (who, listed, on): (u32, bool, bool) = w.arg(radix)?;
        let (x, y): (i32, i32) = w.arg(radix)?;
        Ok(Speaker(ChatAt { who, listed, at: on.then_some((x, y)) }))
    }
}

/// The harness's requests, numbers in hex.
#[derive(Command)]
#[command(hex)]
enum Req {
    Open { who: u32, text: HexBytes },
    Close,
    Disp { still: bool, player: u32, at: Vec<Speaker> },
}

fn main() {
    let names = Names::default();
    let volume =
        std::env::args().nth(1).and_then(|n| Volume::from_id(n.parse().ok()?)).expect("the disc's volumeNum, 1-4");
    let fonts = Fonts::bare(volume);
    let mut chat = ChatMsg::new(volume);
    for line in std::io::stdin().lock().lines() {
        match Req::parse(&line.unwrap()).expect("a request") {
            Req::Open { who, text } => {
                chat.open(who, &text.0, &fonts, &names);
                println!("{{}}");
            }
            Req::Close => {
                chat.close();
                println!("{{}}");
            }
            Req::Disp { still, player, at } => {
                let at: Vec<ChatAt> = at.into_iter().map(|s| s.0).collect();
                let mut draws = Vec::new();
                chat.disp(still, &at, Some(player), &mut draws);
                let mut cells = Vec::new();
                let mut texts = Vec::new();
                for d in &draws {
                    match d {
                        Draw::Send(ps) => {
                            for p in ps {
                                cells.push(format!(
                                    "[{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]",
                                    p.code,
                                    p.dx.to_bits(),
                                    p.dy.to_bits(),
                                    p.sx.to_bits(),
                                    p.sy.to_bits(),
                                    p.su,
                                    p.sv,
                                    p.wu,
                                    p.wv,
                                    p.wi,
                                    p.rgba[0],
                                    p.rgba[1],
                                    p.rgba[2],
                                    p.rgba[3]
                                ));
                            }
                        }
                        Draw::Text { text, dx, dy, rgba, .. } => {
                            let t: Vec<String> = text.iter().map(|b| b.to_string()).collect();
                            texts.push(format!(
                                "[[{}], {}, {}, {}, {}, {}, {}]",
                                t.join(", "),
                                dx.to_bits(),
                                dy.to_bits(),
                                rgba[0],
                                rgba[1],
                                rgba[2],
                                rgba[3]
                            ));
                        }
                        _ => {}
                    }
                }
                let slots: Vec<String> = chat
                    .slots
                    .iter()
                    .map(|s| format!("[{}, {}, {}, {}, {}]", s.cf, s.cn, s.scope[0], s.scope[1], s.scope[2]))
                    .collect();
                println!(
                    "{{\"slots\": [{}], \"cells\": [{}], \"texts\": [{}]}}",
                    slots.join(", "),
                    cells.join(", "),
                    texts.join(", ")
                );
            }
        }
    }
}
