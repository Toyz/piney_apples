//! The enemies (`enemyTbl`): the rows an area's lists register, by the id
//! the tables give.

use piney_data::tables::types as gt;

use crate::text::Text;

/// An enemy, as its row says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enemy {
    pub id: u16,
    pub name: Text,
    /// `ccCharBaseParam.level`.
    pub level: i16,
}

impl Enemy {
    pub(crate) fn of(id: usize, e: &gt::EnemyTable) -> Enemy {
        Enemy { id: id as u16, name: Text::of(e.param.base.name), level: e.param.base.level }
    }
}
