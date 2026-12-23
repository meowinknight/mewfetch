//! Logos of other distributions, from fastfetch (MIT, see assets/distros.LICENSE).
//! assets/distros.txt is made by tools/distros.py, which describes the format.
use crate::info;
use crate::paint::Rgb;
use crate::sys;

const LOGOS: &str = include_str!("../assets/distros.txt");
const START: &str = "%logo ";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Distro {
    header: &'static str, // "rrggbb - rrggbb | name | alias"
    pub art: &'static str,
}

/// All of them, by name.
pub fn all() -> impl Iterator<Item = Distro> {
    // The first one has no line break before it.
    let mut rest = LOGOS.strip_prefix(START);
    std::iter::from_fn(move || {
        let text = rest?;
        let (this, next) = match text.split_once("\n%logo ") {
            Some((this, next)) => (this, Some(next)),
            None => (text, None),
        };
        rest = next;
        let (header, art) = this.split_once('\n')?;
        Some(Distro { header, art })
    })
}

/// Upper case, spaces, - and _ make no difference: "Arch Linux", "arch-linux".
fn key(name: &str) -> String {
    name.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).flat_map(char::to_lowercase).collect()
}

pub fn find(name: &str) -> Option<Distro> {
    let name = key(name);
    all().find(|d| d.names().any(|n| key(n) == name))
}

/// Those with this in one of their names.
pub fn search(part: &str) -> Vec<Distro> {
    let part = key(part);
    all().filter(|d| d.names().any(|n| key(n).contains(&part))).collect()
}

/// Which logo to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    /// logo.txt
    Own,
    /// That of the running system.
    Auto,
    /// A different one each time.
    Random,
    Of(Distro),
}

impl Choice {
    pub fn parse(name: &str) -> Option<Choice> {
        match name.trim() {
            "default" => Some(Choice::Own),
            "auto" => Some(Choice::Auto),
            "random" => Some(Choice::Random),
            name => find(name).map(Choice::Of),
        }
    }

    /// As written in the config file.
    pub fn name(self) -> &'static str {
        match self {
            Choice::Own => "default",
            Choice::Auto => "auto",
            Choice::Random => "random",
            Choice::Of(d) => d.name(),
        }
    }

    /// None is logo.txt, also for a system without a logo of its own.
    pub fn distro(self) -> Option<Distro> {
        match self {
            Choice::Own => None,
            Choice::Auto => info::os_ids().iter().find_map(|id| find(id)),
            Choice::Random => all().nth(sys::random(all().count())),
            Choice::Of(d) => Some(d),
        }
    }
}

impl Distro {
    fn names(&self) -> impl Iterator<Item = &'static str> {
        self.header.split(" | ").skip(1)
    }

    pub fn name(&self) -> &'static str {
        self.names().next().unwrap_or("")
    }

    /// Colours 1 to 9. Missing ones and - are the terminal's text colour.
    pub fn colors(&self) -> [Option<Rgb>; 10] {
        let mut colors = [None; 10];
        let codes = self.header.split(" | ").next().unwrap_or("").split(' ');
        for (slot, code) in colors[1..].iter_mut().zip(codes) {
            *slot = u32::from_str_radix(code, 16).ok().map(|v| ((v >> 16) as u8, (v >> 8) as u8, v as u8));
        }
        colors
    }
}

/// Names side by side in columns, or one per line without a width.
pub fn columns(logos: &[Distro], width: Option<usize>) -> String {
    let cell = logos.iter().map(|d| d.name().chars().count()).max().unwrap_or(0) + 2;
    let across = width.map_or(1, |w| (w / cell).max(1));
    let down = logos.len().div_ceil(across);
    let mut out = String::new();
    for row in 0..down {
        let line: String = logos.iter().skip(row).step_by(down).map(|d| format!("{:<cell$}", d.name())).collect();
        out += line.trim_end();
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_logo_is_found_by_all_its_names() {
        assert_eq!(all().count(), LOGOS.lines().filter(|l| l.starts_with(START)).count());
        for d in all() {
            assert!(!d.art.trim().is_empty() && !d.name().is_empty());
            assert!(d.names().all(|n| find(n) == Some(d)), "{}", d.name());
        }
    }

    #[test]
    fn names_and_colours() {
        assert_eq!(find("linux-from scratch").unwrap().name(), "LinuxFromScratch");
        assert_eq!(find("LFS"), find("LinuxFromScratch"));
        assert_eq!(find("nope"), None);
        // Taken by the option itself, for logo.txt.
        assert_eq!((find("default"), find("auto"), find("random")), (None, None, None));
        for name in ["default", "auto", "random", "Arch_small"] {
            assert!(Choice::parse(name).unwrap().name().eq_ignore_ascii_case(name));
        }
        let d = Distro { header: "ff8000 - 0000ff | x", art: "" };
        assert_eq!(d.colors()[..5], [None, Some((255, 128, 0)), None, Some((0, 0, 255)), None]);
    }

    #[test]
    fn lists() {
        let d = |header| Distro { header, art: "" };
        let v = [d("- | a"), d("- | bcd"), d("- | e")];
        assert_eq!(columns(&v, Some(10)), "a    e\nbcd\n");
        assert_eq!(columns(&v, None), "a\nbcd\ne\n");
    }
}
