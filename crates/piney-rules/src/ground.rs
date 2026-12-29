//! What a mod's model is where one walks on it or against it
//! (docs/port/spots.md, "Solid by its shape").

use serde::Deserialize;

/// What a triangle of a model that is solid is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    pub kind: Kind,
    /// Who stands there is in the shade.
    pub shade: bool,
    /// The camera passes through it, as through the towns' railings.
    pub rail: bool,
}

/// What a floor sounds of under a foot, and what dust there is of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Stone,
    Grass,
    Earth,
    Sand,
    Snow,
    Wood,
}

/// A place where a model's fence has a gap, for another thing's floor to begin
/// there: `within` so much of `x` and `y`, from where the model is put.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gap {
    pub x: i32,
    pub y: i32,
    pub within: i32,
}

impl Gap {
    /// The gap of a model `size` percent of what it was made.
    pub fn sized(self, size: i32) -> Gap {
        let [x, y, within] = [self.x, self.y, self.within].map(|n| n.saturating_mul(size) / 100);
        Gap { x, y, within }
    }

    pub fn has(self, x: f32, y: f32) -> bool {
        (x - self.x as f32).hypot(y - self.y as f32) <= self.within as f32
    }
}

/// What `name` says, and the words of it that say nothing here.
fn read(name: &str) -> (Option<Ground>, Vec<&str>) {
    let (mut ground, mut there, mut others) = (Ground::default(), true, Vec::new());
    for word in name.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty()) {
        match &word.to_lowercase()[..] {
            "stone" => ground.kind = Kind::Stone,
            "grass" => ground.kind = Kind::Grass,
            "earth" => ground.kind = Kind::Earth,
            "sand" => ground.kind = Kind::Sand,
            "snow" => ground.kind = Kind::Snow,
            "wood" => ground.kind = Kind::Wood,
            "shade" => ground.shade = true,
            "rail" => ground.rail = true,
            "nothing" => there = false,
            _ => others.push(word),
        }
    }
    (there.then_some(ground), others)
}

impl Ground {
    /// What the words of a material's name say: `Grass`, `Dark wood Rail.001`,
    /// or None for `Nothing`, which one goes through.
    pub fn named(name: &str) -> Option<Ground> {
        read(name).0
    }

    /// What `text` says that is there to say this.
    pub fn said(text: &str) -> Result<Option<Ground>, String> {
        match read(text) {
            (ground, others) if others.is_empty() => Ok(ground),
            (_, others) => Err(format!(
                "`{}` is none of Stone, Grass, Earth, Sand, Snow, Wood, Shade, Rail and Nothing",
                others[0]
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_materials_name_says_the_ground() {
        let wood = Ground { kind: Kind::Wood, ..Ground::default() };
        assert_eq!(Ground::named("Dark wood.001"), Some(wood));
        assert_eq!(Ground::named("GRASS_Shade"), Some(Ground { kind: Kind::Grass, shade: true, rail: false }));
        assert_eq!([Ground::named("Woodland"), Ground::named("")], [Some(Ground::default()); 2]);
        assert_eq!(Ground::named("Nothing.002"), None);
        assert_eq!(Ground::said("Wood"), Ok(Some(wood)));
        let why = Ground::said("Dark wood").unwrap_err();
        assert!(why.starts_with("`Dark` is none of Stone,"), "{why}");
    }
}
