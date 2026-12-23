//! The ASCII logo: text with ${c1}..${c9} colour markers, from the config folder or built in.
use crate::accent::Accent;
use crate::distros::{Choice, Distro};
use crate::flags::Pride;
use crate::paint::{Depth, Rgb, hex};
use crate::rows::{self, Rows};
use crate::spin::{self, Spin, Style};
use std::path::PathBuf;
use std::{env, fs, io};

const ART: &str = include_str!("../assets/logo.txt");
pub const CONFIG: &str = include_str!("../assets/config");

pub struct Config {
    pub colors: [Option<Rgb>; 10],
    pub flag: Pride,
    pub accent: Accent,
    pub spin: Spin,
    pub spin_style: Style,
    /// Seconds per turn.
    pub spin_time: f32,
    /// In characters.
    pub spin_depth: u32,
    pub logo: Choice,
    pub rows: Rows,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            colors: [None; 10],
            flag: Pride::default(),
            accent: Accent::Flag,
            spin: Spin::Off,
            spin_style: Style::Turn,
            spin_time: 4.0,
            spin_depth: 3,
            logo: Choice::Own,
            rows: rows::all(),
        }
    }
}

/// One row of the art: a character and its colour, or air.
pub type Row = Vec<Option<(char, Option<Rgb>)>>;

pub struct Logo {
    pub width: usize,
    lines: Vec<Vec<(usize, String)>>, // (colour number, text)
    colors: [Option<Rgb>; 10],
}

pub fn config_path(name: &str) -> Option<PathBuf> {
    let dir = env::var_os("XDG_CONFIG_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))?;
    Some(dir.join("mewfetch").join(name))
}

fn config_file(name: &str) -> Option<String> {
    let path = config_path(name)?;
    match fs::read_to_string(&path) {
        Ok(s) => Some(s),
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                eprintln!("mewfetch: {}: {e}", path.display());
            }
            None
        }
    }
}

pub fn config() -> Config {
    let mut config = Config::default();
    parse_config(CONFIG, &mut config);
    if let Some(text) = config_file("config") {
        for line in parse_config(&text, &mut config) {
            eprintln!("mewfetch: config line not understood: {line}");
        }
    }
    config
}

/// A distribution's logo in its own colours, or logo.txt in the given ones.
pub fn load(distro: Option<Distro>, colors: [Option<Rgb>; 10]) -> Logo {
    let (lines, colors) = match distro {
        Some(d) => (parse_art(d.art), d.colors()),
        None => (parse_art(config_file("logo.txt").as_deref().unwrap_or(ART)), colors),
    };
    Logo { width: lines.iter().map(|l| line_width(l)).max().unwrap_or(0), lines, colors }
}

impl Config {
    /// Changes one setting; None if the name or the value makes no sense.
    pub fn set(&mut self, key: &str, value: &str) -> Option<()> {
        let value = value.trim();
        match key {
            "logo" => self.logo = Choice::parse(value)?,
            "flag" => self.flag = Pride::parse(value)?,
            "accent" => self.accent = Accent::parse(value)?,
            "spin" => self.spin = Spin::parse(value)?,
            "spin-style" => self.spin_style = Style::parse(value)?,
            "spin-time" => self.spin_time = value.parse().ok().filter(|t| spin::TIMES.contains(t))?,
            "spin-depth" => self.spin_depth = value.parse().ok().filter(|t| spin::DEPTHS.contains(t))?,
            "rows" => self.rows = rows::parse(value)?,
            _ => {
                let n: usize = key.strip_prefix('c')?.parse().ok().filter(|n| (1..=9).contains(n))?;
                self.colors[n] = Some(hex(value)?);
            }
        }
        Some(())
    }
}

/// Reads "name = value" lines and returns those that made no sense.
pub fn parse_config<'a>(text: &'a str, config: &mut Config) -> Vec<&'a str> {
    let mut set = |line: &str| line.split_once('=').and_then(|(key, value)| config.set(key.trim(), value));
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter(|l| set(l).is_none()).collect()
}

fn parse_art(text: &str) -> Vec<Vec<(usize, String)>> {
    let mut color = 0;
    text.lines()
        .map(|line| {
            let mut parts = vec![(color, String::new())];
            let mut rest = line;
            while let Some(ch) = rest.chars().next() {
                let b = rest.as_bytes();
                if rest.starts_with("${c") && b.len() > 4 && (b'1'..=b'9').contains(&b[3]) && b[4] == b'}' {
                    color = (b[3] - b'0') as usize;
                    parts.push((color, String::new()));
                    rest = &rest[5..];
                } else {
                    parts.last_mut().unwrap().1.push(ch);
                    rest = &rest[ch.len_utf8()..];
                }
            }
            parts.retain(|p| !p.1.is_empty());
            parts
        })
        .collect()
}

fn line_width(line: &[(usize, String)]) -> usize {
    line.iter().map(|(_, s)| s.chars().count()).sum()
}

impl Logo {
    /// Every character with its colour, None for spaces, all rows equally long.
    /// Flags replace all of the logo's own colours; several of them share it side by side.
    pub fn cells(&self, flags: &[Vec<Rgb>]) -> Vec<Row> {
        self.lines
            .iter()
            .enumerate()
            .map(|(y, line)| {
                let chars = line.iter().flat_map(|(c, s)| s.chars().map(move |ch| (ch, *c)));
                let mut row: Row = chars
                    .enumerate()
                    .map(|(x, (ch, c))| {
                        let stripes = flags.get(x * flags.len() / self.width);
                        let color = stripes.map(|s| s[y * s.len() / self.lines.len()]).or(self.colors[c]);
                        (ch != ' ').then_some((ch, color))
                    })
                    .collect();
                row.resize(self.width, None);
                row
            })
            .collect()
    }

    /// The lines in colour, all padded to the same width.
    pub fn paint(&self, d: Depth, flags: &[Vec<Rgb>]) -> Vec<String> {
        self.cells(flags).iter().map(|row| d.cells(row.iter().map(|c| c.unwrap_or((' ', None))))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_become_colours_and_the_rest_is_kept() {
        let art = parse_art("${c2}ab${c1}#`$x\n é${cx}");
        assert_eq!(art[0], [(2, "ab".into()), (1, "#`$x".into())]);
        assert_eq!(art[1], [(1, " é${cx}".into())]);
    }

    #[test]
    fn colours_are_read_and_mistakes_reported() {
        let mut c = Config::default();
        let bad = parse_config("# hi\nc1 = #ff8000\nc0 = #000000\nc2 = red\nflag = enby\nflag = x\n", &mut c);
        assert_eq!(c.colors[1], Some((255, 128, 0)));
        assert_eq!(c.flag.to_string(), "nonbinary");
        assert_eq!(bad, ["c0 = #000000", "c2 = red", "flag = x"]);
    }

    #[test]
    fn the_default_config_is_complete_and_correct() {
        let mut c = Config::default();
        assert!(parse_config(CONFIG, &mut c).is_empty());
        assert_eq!((c.logo, c.spin, c.spin_time, c.spin_depth), (Choice::Auto, Spin::Off, 4.0, 3));
        assert_eq!(c.rows, rows::all());
        for key in ["logo", "flag", "accent", "spin", "spin-style", "spin-time", "spin-depth", "rows", "c1"] {
            assert!(CONFIG.lines().any(|l| l.starts_with(&format!("{key} = "))), "{key}");
        }
        for (key, value) in [("spin-style", "x"), ("spin-time", "0"), ("spin-time", "NaN"), ("spin-depth", "11"), ("rows", "x"), ("x", "1")] {
            assert_eq!(c.set(key, value), None, "{key} = {value}");
        }
    }

    #[test]
    fn stripes_replace_every_colour() {
        let (red, blue) = ((255, 0, 0), (0, 0, 255));
        let mut colors = [None; 10];
        colors[1] = Some((255, 255, 255));
        let logo = Logo { width: 4, lines: parse_art("${c2}aaa${c1}b\n${c2}aaa${c1}b"), colors };
        let d = Depth::True;
        assert_eq!(logo.paint(d, &[vec![red, blue]]), [red, blue].map(|c| d.fg(c, "aaab")));
        // Two flags: one on each half.
        let half = |c, e| d.fg(c, "aa") + &d.fg(e, "ab");
        assert_eq!(logo.paint(d, &[vec![red, blue], vec![blue, red]]), [half(red, blue), half(blue, red)]);
    }
}
