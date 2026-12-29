//! The menus' handlers, called by the task once a frame by the menu open
//! (`ccThMenu`'s jump table at gcmn 0x006e0300, by `CheckMenuType() + 1`).
//! One module per menu or family: PERSONAL and OPTION (`system`), the
//! battle menus, the talk and shop menus ([`talk`], [`merchant`],
//! [`trade`], [`shop`]), the Chaos Gate (`gate`, [`hack`]) and the field
//! objects ([`objects`], [`getitem`]). Every number and its handler is
//! listed in docs/engine/field-ui.md; the port closes a menu it has no
//! handler for (and says so with [`crate::Request::Unported`]).

pub mod breeder;
pub mod chat;
pub mod chat_member;
pub mod drain;
pub mod equip;
pub mod flag_race;
pub mod fountain;
pub mod gate;
pub mod getitem;
pub mod hack;
pub mod inu;
pub mod item;
pub mod keyitem;
pub mod leave;
pub mod merchant;
pub mod objects;
pub mod option;
pub(crate) mod order;
pub mod own;
pub mod party;
pub mod party_menus;
pub mod personal;
pub mod quick;
pub mod record;
pub mod registry;
pub mod shop;
pub mod skill;
pub mod status;
pub mod stream;
pub mod system;
pub mod talk;
pub mod target;
pub mod trade;
pub mod tutorial;
pub(crate) mod under;
pub mod useitem;

use piney_data::operate;
use piney_data::volume::Region;

use crate::Request;
use crate::ctrl::{Ctx, Flow, Instead, MenuCtrl};

/// `ccEvent::CheckOperate(n, flag)`: operation `n` allowed; flag 0 notes it
/// in `operateSet` ([`operate::check`]).
pub fn check_operate(x: &mut Ctx, n: i32, flag: i32) -> bool {
    operate::check(x.texts.volume, x.save.operate, &mut x.save.operate_set, n, flag == 0)
}

/// A menu's handler, run by the task once a frame.
pub type Handler = fn(&mut MenuCtrl, &mut Ctx) -> Flow;
/// A menu's own page in `ExceptionDisp`.
pub type Disp = fn(&mut MenuCtrl, &mut Ctx);

/// What a menu is: the numbers it answers (`CheckMenuType()`), its handler,
/// and its page in `ExceptionDisp` (0x00522460) if it has one.
pub struct MenuDef {
    pub ids: &'static [i16],
    pub run: Handler,
    /// The jump table's case has no break: the handler runs twice a frame
    /// (84's `ItemBoxMenuT`, falling into 85's case).
    pub twice: bool,
    pub disp: Option<Disp>,
}

impl MenuDef {
    const fn new(ids: &'static [i16], run: Handler) -> MenuDef {
        MenuDef { ids, run, twice: false, disp: None }
    }

    const fn disp(self, disp: Disp) -> MenuDef {
        MenuDef { disp: Some(disp), ..self }
    }

    const fn twice(self) -> MenuDef {
        MenuDef { twice: true, ..self }
    }

    /// Menu `id`'s def; None for a number with no handler.
    pub fn of(id: i32) -> Option<&'static MenuDef> {
        let k = usize::try_from(id).ok()?;
        BY_ID.get(k).copied().flatten()
    }
}

/// Every menu the port has, by number (docs/engine/field-ui.md lists them).
pub static MENUS: &[MenuDef] = &[
    MenuDef::new(&[0, 1, 2, 12], system::system_menu),
    MenuDef::new(&[3], chat::chat_menu).disp(chat::chat_menu_disp),
    MenuDef::new(&[4], skill::skill_menu).disp(skill::skill_menu_disp),
    MenuDef::new(&[5], item::item_menu).disp(item::item_menu_disp),
    MenuDef::new(&[6], keyitem::important_item_menu).disp(keyitem::important_item_menu_disp),
    MenuDef::new(&[7], keyitem::throw_item_menu).disp(keyitem::throw_item_menu_disp),
    MenuDef::new(&[8], status::status_menu).disp(status::status_menu_disp),
    MenuDef::new(&[9], party_menus::party_menu),
    MenuDef::new(&[10], leave::gateout_menu),
    MenuDef::new(&[11], leave::logout_menu),
    MenuDef::new(&[13], option::controller_menu).disp(option::controller_menu_disp),
    MenuDef::new(&[14], option::vibration_menu).disp(option::on_off_menu_disp),
    MenuDef::new(&[15], option::screen_menu).disp(option::screen_menu_disp),
    MenuDef::new(&[16], option::sound_menu).disp(option::sound_menu_disp),
    MenuDef::new(&[17], option::reset_menu),
    MenuDef::new(&[18], option::data_drain_demo_menu).disp(option::on_off_menu_disp),
    MenuDef::new(&[19], option::voice_menu).disp(option::on_off_menu_disp),
    MenuDef::new(&[20], option::strwin_menu).disp(option::on_off_menu_disp),
    MenuDef::new(&[21], talk::spc_menu),
    MenuDef::new(&[22], merchant::pc_menu),
    MenuDef::new(&[23], talk::npc_menu),
    MenuDef::new(&[24], |m, x| merchant::merchant_menu(m, x, true)),
    MenuDef::new(&[25, 26], |m, x| merchant::merchant_menu(m, x, false)),
    MenuDef::new(&[27], breeder::breeder_menu),
    MenuDef::new(&[28], gate::gate_menu),
    MenuDef::new(&[29], getitem::get_item_menu),
    MenuDef::new(&[30], getitem::replace_item_menu).disp(item::item_menu_disp),
    MenuDef::new(&[31], status::item_status_menu).disp(status::item_status_menu_disp),
    MenuDef::new(&[32], getitem::item_box_menu),
    MenuDef::new(&[33], getitem::trap_box_menu),
    MenuDef::new(&[34], objects::item_obj_menu),
    MenuDef::new(&[35], objects::trap_obj_menu),
    MenuDef::new(&[36], objects::symbol_menu),
    MenuDef::new(&[37], objects::virus_menu),
    MenuDef::new(&[38], getitem::item_idol_menu),
    MenuDef::new(&[39], objects::time_idol_menu),
    MenuDef::new(&[40], fountain::fountain_menu),
    MenuDef::new(&[41], fountain::fountain_menu2).disp(fountain::fountain_menu_disp2),
    MenuDef::new(&[42], fountain::fountain_menu3).disp(fountain::fountain_menu_disp3),
    MenuDef::new(&[43], objects::food_menu),
    MenuDef::new(&[44], inu::norainu_menu),
    MenuDef::new(&[45], inu::otonainu_menu),
    MenuDef::new(&[46], inu::inu_menu).disp(inu::inu_menu_disp),
    MenuDef::new(&[47], talk::talk_menu),
    MenuDef::new(&[48], trade::trade_menu).disp(trade::trade_menu_disp),
    MenuDef::new(&[49], trade::trade_sub_menu).disp(trade::trade_menu_disp),
    MenuDef::new(&[50], talk::present_menu).disp(talk::present_menu_disp),
    MenuDef::new(&[51], shop::sell_menu).disp(shop::sell_menu_disp),
    MenuDef::new(&[52], shop::buy_menu).disp(shop::buy_menu_disp),
    MenuDef::new(&[53], record::record_menu).disp(record::record_menu_disp),
    MenuDef::new(&[54], shop::item_deposit_menu).disp(shop::item_deposit_menu_disp),
    MenuDef::new(&[55], shop::item_draw_menu).disp(shop::item_draw_menu_disp),
    MenuDef::new(&[56], breeder::breeding_menu).disp(breeder::breeding_menu_disp),
    MenuDef::new(&[57], gate::random_menu).disp(gate::new_menu_disp),
    MenuDef::new(&[58], gate::new_menu).disp(gate::new_menu_disp),
    MenuDef::new(&[59], gate::list_menu).disp(gate::list_menu_disp),
    MenuDef::new(&[60], gate::record_menu).disp(gate::record_menu_disp),
    MenuDef::new(&[61], gate::town_menu).disp(gate::town_menu_disp),
    MenuDef::new(&[62], hack::gt_hack_menu).disp(hack::gt_hack_menu_disp),
    MenuDef::new(&[63], equip::equipment_menu).disp(equip::equipment_menu_disp),
    MenuDef::new(&[64], status::equip_status_menu).disp(status::equip_status_menu_disp),
    MenuDef::new(&[65], target::target_menu),
    MenuDef::new(&[66], drain::data_drain_menu),
    MenuDef::new(&[67], getitem::data_drain_sub_menu),
    MenuDef::new(&[68], party_menus::party_in_menu).disp(party::party_in_menu_disp),
    MenuDef::new(&[69], party_menus::party_out_menu),
    MenuDef::new(&[70], party_menus::party_disband_menu),
    MenuDef::new(&[71], chat_member::chat_menu1),
    MenuDef::new(&[72], chat_member::chat_menu2).disp(skill::skill_menu_disp),
    MenuDef::new(&[73], chat_member::chat_menu3),
    MenuDef::new(&[74], stream::stream_menu),
    MenuDef::new(&[75], tutorial::personal_menu_t),
    MenuDef::new(&[76], tutorial::party_menu_t),
    MenuDef::new(&[77], tutorial::party_in_menu_t).disp(party::party_in_menu_disp),
    MenuDef::new(&[78], gate::gate_menu_t),
    MenuDef::new(&[79], gate::new_menu_t).disp(gate::new_menu_disp),
    MenuDef::new(&[80], tutorial::personal_menu_ts),
    MenuDef::new(&[81], tutorial::skill_menu_t).disp(skill::skill_menu_disp),
    MenuDef::new(&[82], tutorial::target_menu_t),
    MenuDef::new(&[83], tutorial::chat_menu_t).disp(chat::chat_menu_disp),
    MenuDef::new(&[84], getitem::item_box_menu_t).twice(),
    MenuDef::new(&[85], getitem::item_box_menu_t),
    MenuDef::new(&[86], leave::trans_field_menu),
    MenuDef::new(&[87], leave::area_info_menu).disp(gate::new_menu_disp),
    MenuDef::new(&[88], flag_race::flag_race_menu).disp(flag_race::flag_race_menu_disp),
    MenuDef::new(&[89], breeder::rankings_menu).disp(breeder::rankings_menu_disp),
    MenuDef::new(&[90], registry::event_npc_menu),
    MenuDef::new(&[91], registry::item_list_menu).disp(registry::item_list_menu_disp),
    MenuDef::new(&own::MENUS, own::own_menu).disp(own::own_menu_disp),
];

/// The highest menu number, plus one.
const MENU_COUNT: usize = 102;

static BY_ID: std::sync::LazyLock<[Option<&'static MenuDef>; MENU_COUNT]> = std::sync::LazyLock::new(|| {
    let mut by = [None; MENU_COUNT];
    for def in MENUS {
        for &id in def.ids {
            let slot = &mut by[id as usize];
            assert!(slot.is_none(), "menu {id} twice");
            *slot = Some(def);
        }
    }
    by
});

/// A sentence that shows `name` in green: `text`, the name and `tail` (its
/// mark); in Japanese the name comes first and `text` ends the sentence.
pub(crate) fn about(x: &Ctx, text: &[u8], name: &[u8], tail: &[u8]) -> Vec<u8> {
    let green = &x.texts.gi_green[..];
    match x.texts.volume.region() {
        Region::America => [text, green, name, tail].concat(),
        Region::Japan => [green, name, text].concat(),
    }
}

/// The same about `n` of an item: "Give 3 <name>.", `help`'s first piece
/// before the count. In Japanese the name comes first and the count stands
/// between `help`'s first two pieces.
pub(crate) fn about_some(x: &Ctx, help: &[Vec<u8>; 3], n: i32, (cat, id): (i32, i32), tail: &[u8]) -> Vec<u8> {
    let count = piney_desktop::draw::kanji::dec2sjis(x.texts.volume, n, 16, 0);
    let name = x.texts.items.item_name(cat, id);
    match x.texts.volume.region() {
        Region::America => [&help[0][..], &count, &x.texts.talk.talk.green, &name, tail].concat(),
        Region::Japan => [&x.texts.gi_green[..], &name, &help[0], &count, &help[1]].concat(),
    }
}

/// The handler of the menu open.
pub fn handler(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let t = m.check_menu_type();
    if t == m.changing() {
        return Flow::Done;
    }
    let instead = match m.use_instead.take() {
        Some(Instead::OnTarget(cat, id)) => target::use_instead(m, x, (cat, id)),
        Some(Instead::AtOnce(cat, id)) => item::use_instead(m, x, (cat, id)),
        Some(Instead::Quick(q)) => Some(quick::run(m, x, q)),
        None => None,
    };
    if let Some(f) = instead {
        return f;
    }
    if t == -1 {
        return Flow::Done;
    }
    let Some(def) = MenuDef::of(t) else { return unported(m, t as i16, x) };
    if def.twice {
        (def.run)(m, x);
    }
    (def.run)(m, x)
}

/// `ExceptionDisp` (0x00522460): the open menu's own page, by menu.
pub fn exception_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    if let Some(disp) = MenuDef::of(i32::from(m.menu)).and_then(|d| d.disp) {
        disp(m, x);
    }
}

/// A menu the port has no handler for: shut at once.
pub(crate) fn unported(m: &mut MenuCtrl, t: i16, x: &mut Ctx) -> Flow {
    x.req.push(Request::Unported(t));
    m.close_menu(x)
}
