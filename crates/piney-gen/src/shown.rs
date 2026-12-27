//! What a player reads of the generated tables, by type and field: the
//! texts a mod may say in its own words (`piney_data::words`). Everything
//! else that is text names something - a file, a clip, a texture - or is a
//! key: the ranking's names and Kite's go into the save, the forbidden names
//! are matched against what is typed.

/// How a field's texts are marked (`piney-derive`).
#[derive(Clone, Copy)]
enum Shown {
    /// Each string a text of one line.
    Text,
    /// Each list of strings a text, as many lines as the list has.
    Lines,
    /// The same with room for three, as the message window has.
    Window,
    /// The same with no end.
    Page,
}
use Shown::*;

/// The marked fields of each type.
#[rustfmt::skip]
const SHOWN: &[(&str, Shown, &[&str])] = &[
    ("BBSMsgList", Text, &["title", "transname"]),
    ("BBSMsgList", Page, &["message"]),
    ("BBSThreadList", Text, &["title"]),
    ("Book", Text, &[
        "count_stop", "over_times", "over_hours", "over_people", "over_foes", "over_gp",
        "over_things", "title1", "area_msg", "time_msg", "cnt3", "title2", "magic_circle_msg",
        "magic_circle_all_open_msg", "magic_circle_all_open_msg2", "title3", "char_list",
        "trade_total", "char_msg0", "char_msg1", "trade_msg0", "trade_msg1", "trade_msg2",
        "trade_msg3", "on_line", "trade_item", "char_msg2", "back_msg", "title4", "enemy_list",
        "enemy_list_msg0", "enemy_list_msg1", "enemy_list_msg2", "enemy_slain_msg0",
        "enemy_slain_msg1", "enemy_name", "enemy_data", "enemy_level", "enemy_hp", "enemy_sp",
        "enemy_skill", "enemy_item", "nothing", "enemy_weak0", "enemy_weak1", "enemy_weak2",
        "enemy_encount_msg0", "title5", "present_total", "present_total2", "present2", "play_time",
        "time", "friendly", "friendly1", "gp", "title6", "box_open", "break_cnt", "idol_cnt",
        "title7", "fountain", "mush", "granpa", "symbl", "encount_msg", "encount_msg2", "title8",
        "puchi_list", "puchi_food_list", "puchi_name", "puchi_cnt", "puchi_food_total",
        "puchi_num", "puchi_food_total2", "puchi_food", "puchi_food_num", "cnt0", "cnt1", "cnt2",
        "hidden_name", "movie_notice", "unknown",
    ]),
    ("BookMsg", Text, &["str"]),
    ("CharBaseParam", Text, &["name"]),
    ("Combat", Text, &["ride_seek_found", "ride_seek_none", "ride_seek_cancel", "ride_seek_near"]),
    ("Desktop", Text, &[
        "mail_yes", "mail_no", "mail_nores", "mail_send_comp", "mail_sel_remail", "mail_send_mail",
        "mail_newmail", "mail_count", "audio_str_mode", "audio_snd_mode", "audio_lock",
    ]),
    ("DtMenu", Text, &[
        "dialog", "reset_info", "on_off", "voice", "sound", "ctrl", "ctrl_btn", "ctrl_cam",
        "ctrl_mov", "screen_x", "screen_y", "record", "lv",
    ]),
    ("DtMenu", Lines, &[
        "reset_info2", "vibration_info", "voice_info", "strwin_info", "help", "clear_flag",
    ]),
    ("EquipmentParam", Text, &["name"]),
    ("EquipmentParam", Window, &["str"]),
    ("EvMsgData", Text, &["name"]),
    ("EvMsgData", Window, &["str"]),
    ("FieldMenuElement", Text, &["name", "title"]),
    ("FieldUi", Text, &[
        "help", "item_list_tags", "dead_info", "new_mail", "kyvia_status", "race_pause",
        "item_list_rows", "skill_tags", "item_tags", "target_info", "target_warn", "chat_tags",
        "chat_str", "chat_action", "gt_new_str1", "gt_menu_info", "gt_new_str0", "gt_town_str",
        "gt_town_warn", "gt_list_warn", "gt_area_info", "status_menu", "status_class",
        "get_item_str", "trap_menu", "trap_discharge", "show_map", "status_up", "epitaph_unknown",
        "record_str", "imp_tags", "shop_str", "in_battle_warn", "gateout_info", "logout_info",
        "equip_change", "get_skill", "time_idol_str", "fountain_answers", "fountain_names",
        "tpc_talk", "trade_menu_str", "breeder_str", "breeding_str", "hack_bar", "drain_warn",
    ]),
    ("FieldUi", Lines, &[
        "personal_help", "option_help", "skill_help", "item_help", "target_drain_warn",
        "chat_help", "chat_warn", "party_warn", "gate_help", "gt_new_info", "gt_town_help",
        "gate_word_list_msg", "party_in_info", "install_warn", "epitaph_00", "epitaph_00p",
        "epitaph_01", "epitaph_01p", "epitaph_02", "epitaph_02p", "epitaph_03", "epitaph_03p",
        "epitaph_04", "epitaph_04p", "epitaph_10", "epitaph_10p", "epitaph_11", "epitaph_11p",
        "epitaph_m0", "epitaph_m1", "epitaph_m2", "epitaph_m3", "grunty_warn", "grunty_select",
        "status_help", "status_beff", "equip_warn", "party_help", "party_out_info",
        "drain_demo_info", "time_idol_help", "fountain_help", "trade_help", "present_help",
        "buy_help", "sell_help", "deposit_help", "draw_help", "breeding_help", "hack_info",
        "drain_evolution",
    ]),
    ("Game", Text, &["pause_texts"]),
    ("HtmlData", Text, &["title"]),
    ("ItemListStr", Lines, &["none", "bag", "haven", "count"]),
    ("ItemParam", Text, &["name"]),
    ("ItemParam", Window, &["str"]),
    ("LoadDisp", Text, &["server"]),
    ("MailData", Text, &["title", "from"]),
    ("MailData", Page, &["sentence"]),
    ("MenuElement", Text, &["name", "title"]),
    ("NameEntry", Text, &[
        "yes", "no", "reset", "enter", "all_reset", "err_name", "entry_name", "entry_game_name",
        "menu", "modes", "warning",
    ]),
    ("NameEntry", Lines, &["str_msg", "affirmation", "info", "name_info"]),
    ("PartyChat", Text, &[
        "standby_accept", "accept", "use_all_attack_skill_accept", "use_physical_skill_accept",
        "use_magic_skill_accept", "not_use_skill_accept", "buff_accept", "debuff_accept",
        "heal_start", "cure_start", "resurrect_start", "short_of_sp", "nothing_deny",
        "no_battle_mode_deny", "ghost_deny", "condition_red", "thx_heal", "thx_resurrect",
        "thx_buff", "use_ocarina", "no_ocarina_deny", "disable_ocarina_deny", "entered_field",
        "victory", "neutral", "heal_plz", "treatment_plz", "resurrect_plz", "bull",
        "dash_for_enemy", "timid", "small_damaged", "damaged", "fatal_damaged", "attack_small_hit",
        "attack_hit", "attack_fatal_hit", "reencounter", "goto_weapon_shop", "goto_goods_shop",
        "goto_fairy_shop", "goto_magic_shop", "goto_etc", "byebye", "arrive_delta",
        "arrive_lambda", "arrive_sigma", "arrive_omega", "arrive_theta", "goto_record_shop",
        "change_equip_ok", "change_equip_not_skill", "change_equip_not_etc", "attribute_follow",
        "attribute_guard", "attribute_critical", "heal_plz_accept", "skill_accept",
        "assign_accept", "poison_curse", "paralysis_sleep", "charm_confusion", "wait_plz",
        "ghost_condition", "level_down", "level_up", "present_other_fellow", "dead_other_fellow",
        "open_trap_box", "quit_pucciguso", "grats_level_up", "condition_modify_enemy",
        "open_treasure_box", "a_lot_of_enemy", "better_weapon", "worse_weapon",
        "fellow_is_high_level", "walking_talk", "physical_tolerance", "magic_tolerance",
        "use_item", "use_last_item", "only_buff", "only_debuff", "attribute_str", "attribute_str2",
    ]),
    ("RaceRank", Text, &["name"]),
    ("RaceStr", Lines, &[
        "cost", "retry", "no_money", "select", "start", "paused", "quit", "record", "rankings",
        "specs",
    ]),
    ("ReMailData", Text, &["title", "from"]),
    ("ReMailData", Page, &["sentence"]),
    ("SRData", Text, &["str"]),
    ("SkillParam", Text, &["name"]),
    ("SkillParam", Window, &["str"]),
    ("StfRollLine", Text, &["text"]),
    ("StrData", Text, &["name"]),
    ("StrData", Lines, &["comment"]),
    ("Stream", Text, &["opening_text"]),
    ("TaskText", Lines, &["lines"]),
    ("Title", Text, &[
        "yes", "no", "lv", "alltime", "nodeta", "memorycard", "slot1", "slot2", "data", "clear",
        "parody", "noflg_deta", "vol",
    ]),
    ("Title", Lines, &["save_sys_msg"]),
    ("TopPage", Text, &["new_msg", "no_msg", "author", "time", "player"]),
    ("TownCard", Text, &["name", "sub"]),
    ("WallData", Text, &["title"]),
    ("WallData", Lines, &["comment"]),
    ("WaveData", Text, &["title"]),
    ("WaveData", Lines, &["comment"]),
    ("World", Text, &[
        "map_labels", "book", "rtpc_chat", "rtpc_chat_shop", "rtpc_chat_mes", "pg_chat",
        "level_str",
    ]),
];

/// The lists the port reads as so many rows and no other number, by type.
#[rustfmt::skip]
const FIXED: &[(&str, &[&str])] = &[
    ("Battle", &["exp_calc", "drain_erosion", "erosion", "debuff_priority", "buff_priority", "debuff_skill_ability", "debuff_skill_attribute", "buff_skill_ability", "buff_skill_attribute", "item_icons", "item_pages"]),
    ("FieldUi", &["panel_flash", "gt_new_colours", "pl_item_pages", "f_limit", "time_idol_item"]),
];

/// The mark of `ty`'s `field` if it is one of those.
pub fn fixed(ty: &str, field: &str) -> Option<&'static str> {
    let is = FIXED.iter().any(|(name, fields)| *name == ty && fields.contains(&field));
    is.then_some("#[store(fixed)]")
}

/// The mark of `ty`'s `field`, as an attribute: none for what no player
/// reads.
pub fn mark(ty: &str, field: &str) -> Option<&'static str> {
    let (_, shown, _) = SHOWN.iter().find(|(name, _, fields)| *name == ty && fields.contains(&field))?;
    Some(match shown {
        Text => "#[store(text)]",
        Lines => "#[store(lines)]",
        Window => "#[store(lines = 3)]",
        Page => "#[store(page)]",
    })
}
