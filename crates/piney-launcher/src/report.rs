//! "Copy bug report" and "Report on GitHub": the facts a bug report needs
//! (the version and commit, the system, the graphics adapter, the discs,
//! the save folder, the gamepads as the launcher sees them, the newest
//! log's last lines) as one text, with the home folder and the
//! user's name taken out of it. It goes to the clipboard, or into the
//! browser's new-issue page; nothing is ever sent by the program itself.

use std::fmt::Write as _;
use std::path::Path;

/// The repository, its releases (for updates), its issues and the
/// new-issue page. Opened in the browser only when the player asks.
pub const REPO: &str = "https://github.com/Toyz/piney_apples";
pub const RELEASES: &str = "https://github.com/Toyz/piney_apples/releases";
pub const ISSUES: &str = "https://github.com/Toyz/piney_apples/issues";
pub const NEW_ISSUE: &str = "https://github.com/Toyz/piney_apples/issues/new";
/// The most of a report a URL carries (browsers and GitHub cut longer).
const URL_BODY_MAX: usize = 6000;

/// The facts of a report.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// piney-apples's version, and the game's build line.
    pub version: String,
    pub build: String,
    pub os: String,
    pub gpu: String,
    /// One line per volume: what was given and its state.
    pub discs: Vec<String>,
    /// The save folder the game plays with.
    pub saves: String,
    /// Every gamepad the launcher sees, one per line (`piney_controls`).
    pub pads: Vec<String>,
    /// The newest log's name and last lines.
    pub log_name: String,
    pub log_tail: Vec<String>,
}

impl Facts {
    /// The whole report for the clipboard: a place to say what happened,
    /// then the facts.
    pub fn text(&self, home: Option<&Path>, user: Option<&str>) -> String {
        let what = "**What happened** (where you were, what you did, what you expected):\n\n\n";
        format!("{what}\n{}", self.system(home, user))
    }

    /// The facts alone (the bug form's System report), the home folder and
    /// user name taken out.
    pub fn system(&self, home: Option<&Path>, user: Option<&str>) -> String {
        let mut t = String::new();
        let _ = writeln!(t, "**System**\n");
        let _ = writeln!(t, "- piney-apples {}, {}", self.version, self.build);
        let _ = writeln!(t, "- OS: {}", self.os);
        let _ = writeln!(t, "- GPU: {}", self.gpu);
        let _ = writeln!(t, "\n**Discs**\n");
        for d in &self.discs {
            let _ = writeln!(t, "- {d}");
        }
        let _ = writeln!(t, "\nSave folder: {}", self.saves);
        let _ = writeln!(t, "\n**Gamepads**\n");
        for p in &self.pads {
            let _ = writeln!(t, "- {p}");
        }
        if !self.log_tail.is_empty() {
            let _ = writeln!(t, "\n**Last lines of {}**\n\n```", self.log_name);
            for l in &self.log_tail {
                let _ = writeln!(t, "{l}");
            }
            let _ = writeln!(t, "```");
        }
        scrub(&t, home, user)
    }
}

/// `text` with the home folder written `~` and the user's name `<user>`
/// (only where it stands as a whole name, three letters or more).
pub fn scrub(text: &str, home: Option<&Path>, user: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(home) = home.map(|h| h.display().to_string()).filter(|h| h.len() > 1) {
        for form in [home.clone(), home.replace('\\', "/"), home.replace('/', "\\")] {
            out = out.replace(&form, "~");
        }
    }
    if let Some(user) = user.filter(|u| u.chars().count() >= 3) {
        out = replace_word(&out, user, "<user>");
    }
    out
}

/// Every whole-word `word` in `text` (no letter, digit, `_`, `-` or `.`
/// on either side) as `with`, ignoring case.
fn replace_word(text: &str, word: &str, with: &str) -> String {
    let lower = text.to_lowercase();
    let w = word.to_lowercase();
    // Lower-casing changed the length: leave such text alone.
    if lower.len() != text.len() {
        return text.to_string();
    }
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(&w) {
        let start = at + found;
        let end = start + w.len();
        let before = text[..start].chars().next_back().is_some_and(part);
        let after = text[end..].chars().next().is_some_and(part);
        out.push_str(&text[at..start]);
        out.push_str(if before || after { &text[start..end] } else { with });
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// The repository's bug form (.github/ISSUE_TEMPLATE/bug.yml) and its
/// System report field, which the new-issue page fills from the URL.
const BUG_FORM: &str = "bug.yml";
const REPORT_FIELD: &str = "report";

/// The bug form with the title and the System report filled in, the
/// report cut to what a URL carries.
pub fn issue_url(title: &str, report: &str) -> String {
    let report = if report.len() > URL_BODY_MAX {
        let mut cut = URL_BODY_MAX;
        while !report.is_char_boundary(cut) {
            cut -= 1;
        }
        format!("{}\n...\n(cut: \"Copy bug report\" has all of it)", &report[..cut])
    } else {
        report.to_string()
    };
    format!("{NEW_ISSUE}?template={BUG_FORM}&title={}&{REPORT_FIELD}={}", encode(title), encode(&report))
}

/// Percent-encoding for a query value.
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// The system, as plainly as it can be said without asking it more.
pub fn os_line() -> String {
    let base = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    let pretty = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string()));
    match pretty {
        Some(p) => format!("{p} ({base})"),
        None => base,
    }
}

/// The graphics adapter the game would take (a high-performance one, as
/// piney-render-classic asks), its driver and backend.
pub fn gpu_line() -> String {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    };
    match pollster::block_on(instance.request_adapter(&options)) {
        Ok(a) => {
            let i = a.get_info();
            format!("{} ({:?}, {} {})", i.name, i.backend, i.driver, i.driver_info).trim().to_string()
        }
        Err(e) => format!("none found ({e})"),
    }
}

/// The user's home folder and name, to take out of a report.
pub fn who() -> (Option<std::path::PathBuf>, Option<String>) {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(std::path::PathBuf::from);
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok();
    (home, user)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_out_the_home_folder_and_the_name() {
        let text = "card /home/helba/x and C:\\Users\\helba\\y, helba's, helbatross, helba-2";
        let s = scrub(text, Some(Path::new("/home/helba")), Some("helba"));
        assert_eq!(s, "card ~/x and C:\\Users\\<user>\\y, <user>'s, helbatross, helba-2");
        let win = scrub("D:/games and C:\\Users\\Bob\\AppData", Some(Path::new("C:\\Users\\Bob")), Some("Bob"));
        assert_eq!(win, "D:/games and ~\\AppData");
        // Two letters is too short to take out safely.
        assert_eq!(scrub("an ox", None, Some("ox")), "an ox");
    }

    #[test]
    fn the_issue_url() {
        let u = issue_url("Crash in Mac Anu", "a b&c\n");
        assert_eq!(u, format!("{NEW_ISSUE}?template=bug.yml&title=Crash%20in%20Mac%20Anu&report=a%20b%26c%0A"));
        let long = "x".repeat(10_000);
        assert!(issue_url("t", &long).len() < 6200);
    }

    #[test]
    fn the_report_names_what_it_should() {
        let f = Facts {
            version: "0.1.0".into(),
            build: "piney-game build abc1234".into(),
            os: "linux x86_64".into(),
            gpu: "Some GPU (Vulkan)".into(),
            discs: vec!["Infection (SLUS_202.67): ready".into()],
            saves: "/home/u/Sync/piney saves".into(),
            pads: vec!["pad hid 0 connected: \"DualSense Wireless Controller\"".into()],
            log_name: "game-1.log".into(),
            log_tail: vec!["/home/u/piney/piney-apples-data/game".into()],
        };
        let t = f.text(Some(Path::new("/home/u")), Some("u"));
        for want in [
            "0.1.0",
            "abc1234",
            "linux x86_64",
            "Some GPU",
            "**Gamepads**",
            "DualSense Wireless Controller",
            "SLUS_202.67",
            "~/piney/piney-apples-data/game",
            "Save folder: ~/Sync/piney saves",
        ] {
            assert!(t.contains(want), "{want} in {t}");
        }
        // The form asks what happened itself: its System report is the facts.
        let s = f.system(Some(Path::new("/home/u")), Some("u"));
        assert!(s.starts_with("**System**") && t.ends_with(&s));
    }
}
