//! Not the game's: a character made one of another class
//! (`piney_rules::Action::SetClass`), which the game has nobody do. The class
//! says what weapons they bear and how heavy an armour, so what they have on
//! changes with it, and the skills with that, by the Equipment page's own hands.

use std::fmt;

use piney_battle::param::{SpcParam, job_weapon, ty};
use piney_battle::rules::item::CategoryOrder;
use piney_data::save::{Class, SaveData, Stock, bag, by_id};
use piney_desktop::SaveState;

use crate::menus::equip::{EquipRaw, calc_real, change_equipment, drop_skills, slot};
use crate::menus::personal::PersTexts;
use crate::world::CharInfo;

/// The armour's categories, head to legs.
const ARMOUR: std::ops::RangeInclusive<i32> = 6..=9;

/// Why somebody stays what they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Their bag has no place for what they would take off.
    Full,
    /// The class has no such weapon.
    NoWeapon(i32),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Full => write!(f, "the bag has no room for what they would take off"),
            Refused::NoWeapon(id) => write!(f, "the class has no weapon {id}"),
        }
    }
}

/// Character `id` made one of `class` in the save, their numbers worked out
/// again; the weapon is still to be hung on the model.
pub fn change(
    x: &PersTexts,
    save: &mut SaveState,
    id: usize,
    class: Class,
    weapon: Option<i32>,
) -> Result<(), Refused> {
    save.save = changed(&save.save, &x.equip_raw, &x.category_order, id, class, weapon)?;
    // A record in the save is always one of the party's.
    calc_real(&x.battle, save, &mut CharInfo { types: ty::PC as u32, id: id as i16, ..CharInfo::default() });
    Ok(())
}

/// `save` with character `id` one of `class`: `weapon` in their hands, or with
/// none named the best they have, and armour they may wear.
fn changed(
    save: &SaveData,
    raw: &EquipRaw,
    order: &CategoryOrder,
    id: usize,
    class: Class,
    weapon: Option<i32>,
) -> Result<SaveData, Refused> {
    let mut save = save.clone();
    let mut p = SpcParam::from_save(&save, id);
    let (cat, most) = job_weapon(class.job().into());
    if let Some(row) = weapon.filter(|&row| !raw.has(cat, row)) {
        return Err(Refused::NoWeapon(row));
    }
    let was = Class::of(p.job);
    if was == Some(class) && weapon.is_none_or(|row| row == i32::from(p.equipment[4])) {
        return Ok(save);
    }
    let skills_at = by_id::skill_list(id);
    let mut skills: [i16; 20] = std::array::from_fn(|k| save.i16(skills_at + 2 * k));

    let new = weapon.unwrap_or_else(|| best(&save, raw, id, cat, most));
    let old = was.map(|c| i32::from(c.job())).filter(|_| p.equipment[4] >= 0);
    if let Some(old) = old {
        drop_skills(raw, &p.equipment, &mut skills, old, p.job);
    }
    swap(&mut save, order, id, (cat, new), old.map(|cat| (cat, i32::from(p.equipment[4]))))?;
    (p.job, p.equipment[4]) = (class.job(), new as i16);
    change_equipment(raw, &mut p.equipment, &mut skills, cat, -1, p.job);

    for cat in ARMOUR {
        let worn = slot(cat).map_or(-1, |s| i32::from(p.equipment[s]));
        if worn >= 0 && raw.level(cat, worn) > most {
            let new = best(&save, raw, id, cat, most);
            swap(&mut save, order, id, (cat, new), Some((cat, worn)))?;
            change_equipment(raw, &mut p.equipment, &mut skills, cat, new, p.job);
        }
    }
    p.store(&mut save, id);
    skills.iter().enumerate().for_each(|(k, &v)| save.set_i16(skills_at + 2 * k, v));
    Ok(save)
}

/// The best of category `cat` that character `id` carries and may wear, which
/// is the dearest: a dearer piece never names a lower level. With none it is
/// the first there is.
fn best(save: &SaveData, raw: &EquipRaw, id: usize, cat: i32, most: i16) -> i32 {
    let held = save.stock(Stock::Bag(id)).filter(|h| i32::from(h.category) == cat).map(|h| i32::from(h.id));
    let fit = held.filter(|&row| raw.has(cat, row) && raw.level(cat, row) <= most);
    fit.max_by_key(|&row| raw.price(cat, row)).or_else(|| raw.first(cat, most)).unwrap_or(0)
}

/// The piece `new`, by category and row, out of character `id`'s bag, if it is
/// in there, and `old` into it.
fn swap(
    save: &mut SaveData,
    order: &CategoryOrder,
    id: usize,
    new: (i32, i32),
    old: Option<(i32, i32)>,
) -> Result<(), Refused> {
    let ch = id as i32;
    bag::del_item(save, ch, new.0, new.1, 1);
    if let Some((cat, row)) = old {
        if bag::get_item_num(save, ch, cat, row) == 0 && bag::get_item_slot(save, ch) < 0 {
            return Err(Refused::Full);
        }
        bag::add_item(save, order, ch, cat, row, 1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use piney_battle::Tables;
    use piney_battle::param::elm;
    use piney_data::save::BAG_SLOTS;
    use piney_data::store::has_tables;
    use piney_data::volume::Volume;

    use super::*;

    const KITE: usize = 0;

    struct Kit {
        raw: EquipRaw,
        order: CategoryOrder,
        save: SaveData,
    }

    /// Kite with nothing in his bag, his own class and `worn`, head to weapon.
    fn kit(volume: Volume, worn: [i16; 5]) -> Option<Kit> {
        if !has_tables(volume) {
            eprintln!("skipped: no tables of {volume}");
            return None;
        }
        let raw = EquipRaw::of(volume, &Tables::of(volume));
        let mut save = SaveData::new();
        for k in 0..BAG_SLOTS {
            let at = by_id::item_list(KITE) + 4 * k;
            save.set_i16(at, -1);
            save.set_u8(at + 2, 0xff);
        }
        let mut p = SpcParam::from_save(&save, KITE);
        p.equipment = [worn[0], worn[1], worn[2], worn[3], worn[4], -1];
        let mut skills = [-1; 20];
        for cat in [0, 6, 7, 8, 9] {
            change_equipment(&raw, &mut p.equipment, &mut skills, cat, -1, p.job);
        }
        p.store(&mut save, KITE);
        skills.iter().enumerate().for_each(|(k, &v)| save.set_i16(by_id::skill_list(KITE) + 2 * k, v));
        Some(Kit { raw, order: bag::category_order(volume), save })
    }

    impl Kit {
        fn give(&mut self, cat: i32, row: i32) {
            bag::add_item(&mut self.save, &self.order, KITE as i32, cat, row, 1);
        }

        fn is(&mut self, class: Class, weapon: Option<i32>) -> Result<(), Refused> {
            self.save = changed(&self.save, &self.raw, &self.order, KITE, class, weapon)?;
            Ok(())
        }

        fn worn(&self) -> (Option<Class>, [i16; 5]) {
            let e = SpcParam::from_save(&self.save, KITE).equipment;
            (self.save.class(KITE), [e[0], e[1], e[2], e[3], e[4]])
        }

        fn bag(&self) -> Vec<(i8, i16, i8)> {
            self.save.stock(Stock::Bag(KITE)).map(|h| (h.category, h.id, h.count)).collect()
        }

        /// The skills he has, and those that what he has on brings.
        fn skills(&self) -> [Vec<i16>; 2] {
            let has = (0..20).map(|k| self.save.i16(by_id::skill_list(KITE) + 2 * k)).filter(|&s| s >= 0).collect();
            let p = SpcParam::from_save(&self.save, KITE);
            let mut brings = [-1; 20];
            let mut eq = p.equipment;
            for cat in [i32::from(p.job), 6, 7, 8, 9] {
                change_equipment(&self.raw, &mut eq, &mut brings, cat, -1, p.job);
            }
            [has, brings.into_iter().filter(|&s| s >= 0).collect()]
        }
    }

    /// Each class in turn, on every disc: its own weapon in his hands and the
    /// one before in the bag, no armour he may not wear, and the skills of what
    /// he has on, no more and no fewer. Himself again he has all he had.
    #[test]
    fn he_is_of_each_class_and_himself_again() {
        for volume in Volume::PLAYED {
            let Some(mut k) = kit(volume, [25, 26, 27, 28, 12]) else { continue };
            k.give(10, 0);
            let (own, bag, skills) = (k.worn(), k.bag(), k.skills());
            assert_eq!(own.0, Some(Class::TwinBlade));
            for class in Class::ALL {
                k.is(class, None).unwrap();
                let (now, worn) = k.worn();
                let most = job_weapon(class.job().into()).1;
                assert_eq!(now, Some(class), "{volume}");
                let light = (6..).zip(&worn[..4]).all(|(cat, &row)| k.raw.level(cat, row.into()) <= most);
                assert!(light, "{volume}: a {class:?} in {worn:?}");
                let [has, brings] = k.skills();
                assert_eq!(has, brings, "{volume}: a {class:?} in {worn:?}");
                println!("{volume}: {class:?} in {worn:?}, the bag {:?}", k.bag());
            }
            assert_eq!(k.worn().1, [0, 0, 0, 0, 0], "{volume}: a Wavemaster wears no gloves of leather");
            k.is(Class::TwinBlade, None).unwrap();
            assert_eq!(k.worn(), (own.0, [0, 0, 0, 0, 12]), "{volume}: his armour is in the bag");
            let table = [own.1[0], own.1[1], own.1[2], own.1[3]];
            for (cat, row) in (6..).zip(table) {
                assert_eq!(bag::get_item_num(&k.save, 0, cat, row.into()), 1);
                let mut p = SpcParam::from_save(&k.save, KITE);
                let mut list: [i16; 20] = std::array::from_fn(|n| k.save.i16(by_id::skill_list(KITE) + 2 * n));
                change_equipment(&k.raw, &mut p.equipment, &mut list, cat, row.into(), p.job);
                p.store(&mut k.save, KITE);
                list.iter().enumerate().for_each(|(n, &v)| k.save.set_i16(by_id::skill_list(KITE) + 2 * n, v));
                bag::del_item(&mut k.save, 0, cat, row.into(), 1);
            }
            assert_eq!((k.worn(), k.skills()), (own, skills), "{volume}");
            // The five weapons he was handed are his.
            assert_eq!(k.bag().len(), bag.len() + 5, "{volume}");
        }
    }

    /// The best he carries, or the one that is named: out of the bag where it
    /// is in it.
    #[test]
    fn he_takes_the_best_he_has_or_the_one_named() {
        let Some(mut k) = kit(Volume::Inf, [0, 0, 0, 0, 0]) else { return };
        let dearest = (0..97).max_by_key(|&row| k.raw.price(2, row)).unwrap();
        for row in [3, dearest, 7] {
            k.give(2, row);
        }
        k.give(1, 9);
        k.is(Class::HeavyBlade, None).unwrap();
        assert_eq!(k.worn().1[4], dearest as i16);
        assert_eq!(k.bag(), [(0, 0, 1), (1, 9, 1), (2, 3, 1), (2, 7, 1)]);
        let as_it_is = k.save.clone();
        k.is(Class::HeavyBlade, None).unwrap();
        assert!(k.save.record() == as_it_is.record(), "he is one already");
        k.is(Class::HeavyBlade, Some(3)).unwrap();
        assert_eq!((k.worn().1[4], bag::get_item_num(&k.save, 0, 2, dearest)), (3, 1));
        k.is(Class::LongArm, Some(20)).unwrap();
        assert_eq!((k.worn().1[4], bag::get_item_num(&k.save, 0, 4, 20)), (20, 0), "new");
        assert_eq!(k.is(Class::LongArm, Some(5000)), Err(Refused::NoWeapon(5000)));
        assert_eq!(k.is(Class::LongArm, Some(-1)), Err(Refused::NoWeapon(-1)));
    }

    /// With no room for all he would take off he stays what he is, in what he
    /// has on.
    #[test]
    fn with_a_full_bag_he_stays_what_he_is() {
        let Some(mut k) = kit(Volume::Qua, [25, 0, 0, 0, 12]) else { return };
        for row in 0..39 {
            k.give(11, row);
        }
        let before = k.save.clone();
        assert_eq!(k.is(Class::Wavemaster, None), Err(Refused::Full), "his blades have a place, his hood has none");
        assert!(k.save.record() == before.record());
        k.is(Class::Blademaster, None).unwrap();
        assert_eq!(k.is(Class::HeavyBlade, None), Err(Refused::Full));
        k.give(0, 12);
        assert_eq!(k.is(Class::TwinBlade, Some(0)), Err(Refused::Full));
        k.is(Class::TwinBlade, Some(12)).unwrap_err();
        bag::del_item(&mut k.save, 0, 11, 0, 1);
        k.is(Class::TwinBlade, None).unwrap();
        assert_eq!(k.worn(), (Some(Class::TwinBlade), [25, 0, 0, 0, 12]));
    }

    /// The numbers of what he has on count as soon as he has it on.
    #[test]
    fn his_numbers_are_the_new_weapon_s() {
        let volume = Volume::Inf;
        let Some(k) = kit(volume, [0, 0, 0, 0, 0]) else { return };
        let texts = PersTexts::of(volume, Tables::of(volume));
        let mut state = SaveState::new(k.save);
        change(&texts, &mut state, KITE, Class::HeavyBlade, Some(60)).unwrap();
        let p = SpcParam::from_save(&state.save, KITE);
        let mut adds = 0;
        for (cat, row) in [(2, 60), (6, 0), (7, 0), (8, 0), (9, 0)] {
            adds += i32::from(k.raw.elm(cat, row)[elm::P_ATK]);
        }
        assert_eq!(i32::from(p.tune[elm::P_ATK]), adds);
    }
}
