//! What of a scene file to show: `--anime`, `--model`, `--hide` and
//! `--placed-only`, and what the window's keys change of it.

/// An animation or a model of a file, by its number (from 0) or by part of
/// its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    Number(usize),
    /// In lower case.
    Name(String),
}

impl Which {
    pub fn is(&self, number: usize, name: &str) -> bool {
        match self {
            Which::Number(n) => *n == number,
            Which::Name(part) => name.to_ascii_lowercase().contains(part.as_str()),
        }
    }

    /// The first of `names` it is.
    pub fn find(&self, names: &[String]) -> Option<usize> {
        names.iter().enumerate().position(|(i, name)| self.is(i, name))
    }
}

impl From<&str> for Which {
    fn from(s: &str) -> Which {
        s.parse().map_or_else(|_| Which::Name(s.to_ascii_lowercase()), Which::Number)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Pick {
    /// The animation that poses the file; its first without one.
    pub anime: Option<Which>,
    /// One model alone.
    pub only: Option<Which>,
    /// Models left out, such as the sky domes round a boss.
    pub hide: Vec<Which>,
    /// Only the models the executable's table places (a town without its
    /// sky).
    pub placed_only: bool,
}

impl Pick {
    pub fn hides(&self, number: usize, name: &str) -> bool {
        self.hide.iter().any(|h| h.is(number, name))
    }

    /// For a file shown with the one picked from: a number is that file's
    /// own, a hidden name holds for both.
    pub fn for_companion(&self) -> Pick {
        let hide = self.hide.iter().filter(|h| matches!(h, Which::Name(_))).cloned().collect();
        Pick { hide, ..Pick::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_or_part_of_a_name() {
        let names = ["ANM_cwm1nut0", "ANM_cwm1mag2", "ANM_cwm1mag3"].map(String::from);
        assert_eq!(Which::from("1").find(&names), Some(1));
        assert_eq!(Which::from("MAG3").find(&names), Some(2));
        assert_eq!(Which::from("mag").find(&names), Some(1));
        assert_eq!(Which::from("3").find(&names), None);
        assert_eq!(Which::from("run0").find(&names), None);
    }

    #[test]
    fn a_companion_keeps_the_hidden_names() {
        let pick =
            Pick { anime: Some(Which::Number(2)), hide: vec![Which::Number(0), "dom".into()], ..Pick::default() };
        let other = pick.for_companion();
        assert_eq!((other.anime.is_none(), &other.hide[..]), (true, &[Which::from("dom")][..]));
        assert!(other.hides(0, "OBJ_ex8dom1") && !other.hides(0, "OBJ_ex8body1"));
    }
}
