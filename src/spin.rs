//! The spinning logo: the ASCII art as a solid a few characters thick, turning around its middle.
use crate::logo::{Config, Logo, Row};
use crate::paint::{Depth, GREY, Rgb, mix};
use crate::{Line, sys, visible_width};
use std::f32::consts::TAU;
use std::fmt;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

/// Allowed seconds per turn, and thickness in characters.
pub const TIMES: RangeInclusive<f32> = 0.5..=60.0;
pub const DEPTHS: RangeInclusive<u32> = 1..=10;
const FRAME: Duration = Duration::from_millis(33);
/// How often the text is brought up to date.
const REFRESH: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spin {
    Off,
    /// Until a key is pressed.
    Endless,
    Turns(u32),
}

impl Spin {
    pub fn parse(value: &str) -> Option<Spin> {
        match value.trim() {
            "on" => Some(Spin::Endless),
            "off" => Some(Spin::Off),
            n => n.parse().ok().map(|n| if n == 0 { Spin::Off } else { Spin::Turns(n) }),
        }
    }
}

/// As written in the config file.
impl fmt::Display for Spin {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Spin::Off => f.write_str("off"),
            Spin::Endless => f.write_str("on"),
            Spin::Turns(n) => write!(f, "{n}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// Around, like a revolving door.
    Turn,
    /// From side to side, never showing the back.
    Swing,
    /// Head over heels.
    Tumble,
}

const STYLES: [(&str, Style); 3] = [("turn", Style::Turn), ("swing", Style::Swing), ("tumble", Style::Tumble)];
/// How far a swing goes to each side, in radians.
const SWING: f32 = 0.9;

impl Style {
    pub fn parse(value: &str) -> Option<Style> {
        STYLES.iter().find(|s| s.0 == value.trim()).map(|s| s.1)
    }

    pub fn name(self) -> &'static str {
        STYLES.iter().find(|s| s.1 == self).map_or("", |s| s.0)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Front,
    Back,
    Edge,
}

/// What is on screen already: `rows` lines and an empty one, with the cursor below them.
pub struct Scene<'a> {
    pub logo: &'a Logo,
    pub depth: Depth,
    pub flags: &'a [Vec<Rgb>],
    pub config: &'a Config,
    pub rows: usize,
    pub art_top: usize,
    pub text_top: usize,
    /// Columns left of the text.
    pub left: usize,
}

/// Turns of the logo while the colours of the labels go once all the way down.
const TURNS_PER_SHIFT: f64 = 2.0;

/// Spins the logo until it is done, then leaves it facing front. Meanwhile `live` is asked for
/// the text once a second, and `paint` colours it for how far the colours have moved.
pub fn run(
    s: &Scene,
    mut lines: Vec<Line>,
    live: impl Fn() -> Vec<Line>,
    paint: impl Fn(&[Line], f32) -> Vec<String>,
) {
    let mut text = paint(&lines, 0.0);
    let (spin, style, d) = (s.config.spin, s.config.spin_style, s.depth);
    let width = |lines: &[String]| s.left + lines.iter().map(|l| visible_width(l)).max().unwrap_or(0);
    let up = s.rows + 1;
    let fits = |width: usize| sys::size().is_some_and(|(columns, rows)| width <= columns && up < rows);
    if spin == Spin::Off || !fits(width(&text)) {
        return;
    }
    let Some(keys) = sys::Keys::watch() else { return };

    let draw = |art: &[String], text: &[Option<String>], before: &str, after: &str| {
        // ?2026 asks the terminal to show the frame in one go.
        let mut out = format!("{before}\x1b[?2026h\x1b[{up}A");
        for i in 0..s.rows {
            if let Some(line) = i.checked_sub(s.art_top).and_then(|i| art.get(i)) {
                out += &format!("\r{line}");
            }
            if let Some(Some(line)) = i.checked_sub(s.text_top).and_then(|i| text.get(i)) {
                out += &format!("\x1b[{}G{line}\x1b[K", s.left + 1);
            }
            out.push('\n');
        }
        out += &format!("\n\r\x1b[?2026l{after}");
        let mut stdout = io::stdout().lock();
        stdout.write_all(out.as_bytes()).and_then(|_| stdout.flush())
    };

    // Every flag gets a side of its own, unless the back is never seen.
    let faces: Vec<Vec<Row>> = match style {
        Style::Swing => vec![s.logo.cells(s.flags)],
        _ if s.flags.is_empty() => vec![s.logo.cells(&[])],
        _ => s.flags.iter().map(|f| s.logo.cells(std::slice::from_ref(f))).collect(),
    };
    let still = s.logo.paint(d, if style == Style::Swing { s.flags } else { &s.flags[..s.flags.len().min(1)] });

    let start = Instant::now();
    let mut refreshed = start;
    let mut resized = false;
    while !keys.pressed(FRAME) {
        let turns = start.elapsed().as_secs_f64() / s.config.spin_time as f64;
        if matches!(spin, Spin::Turns(n) if turns >= n as f64) {
            break;
        }
        if refreshed.elapsed() >= REFRESH {
            refreshed = Instant::now();
            let new = live();
            // A row that came or went would move the others.
            if new.len() == lines.len() && fits(width(&paint(&new, 0.0))) {
                lines = new;
            }
        }
        let new = paint(&lines, (turns / TURNS_PER_SHIFT).fract() as f32);
        let changed: Vec<_> = new.iter().zip(&text).map(|(new, old)| (new != old).then(|| new.clone())).collect();
        text = new;
        // Once lines have wrapped there is no telling where the logo is.
        resized = !fits(width(&text));
        let angle = match style {
            Style::Swing => (turns.fract() as f32 * TAU).sin() * SWING,
            _ => turns.fract() as f32 * TAU,
        };
        // The next flag comes when the logo is seen from the edge.
        let face = &faces[if style == Style::Swing { 0 } else { (turns * 2.0 + 0.5) as usize % faces.len() }];
        let art = frame(face, s.logo.width, style, s.config.spin_depth as f32, angle, d);
        if resized || draw(&art, &changed, "\x1b[?25l", "").is_err() {
            break;
        }
    }
    if resized {
        let _ = io::stdout().write_all(b"\x1b[?25h");
    } else {
        let _ = draw(&still, &[], "", "\x1b[?25h");
    }
}

/// The art turned by `angle`, seen from the front without perspective.
fn frame(art: &[Row], width: usize, style: Style, thickness: f32, angle: f32, d: Depth) -> Vec<String> {
    let facing = angle.cos().abs();
    let height = art.len();
    // Tumbling is turning with columns in place of rows. A row is as high as two characters are wide.
    let columns: Vec<Row> = match style {
        Style::Tumble => (0..width).map(|x| art.iter().map(|row| row[x]).collect()).collect(),
        _ => vec![],
    };
    let see = |x: usize, y: usize| {
        let (seen, behind) = match style {
            Style::Tumble => (look(&columns[x], height, thickness / 2.0, y, angle), UPSIDE_DOWN),
            _ => (look(&art[y], width, thickness, x, angle), MIRRORED),
        };
        match seen {
            None => (' ', None),
            Some((ch, color, Side::Edge)) => (ch, Some(mix((0, 0, 0), color.unwrap_or(GREY), 0.5))),
            Some((ch, color, side)) => (
                if side == Side::Back { behind.of(ch) } else { ch },
                color.map(|c| mix((0, 0, 0), c, 0.6 + 0.4 * facing)),
            ),
        }
    };
    (0..height).map(|y| d.cells((0..width).map(|x| see(x, y)))).collect()
}

/// What is seen in screen column `x`: follows the line of sight through the row, nearest first.
/// For tumbling, the row is a column of the art and `x` a line.
fn look(row: &Row, width: usize, thickness: f32, x: usize, angle: f32) -> Option<(char, Option<Rgb>, Side)> {
    let middle = width as f32 / 2.0;
    let x = x as f32 + 0.5 - middle;
    let (sin, mut cos) = angle.sin_cos();
    // Exactly from the side the line of sight never meets the faces.
    if cos.abs() < 1e-4 {
        cos = 1e-4;
    }
    // Where along the row the line goes in through the near face and out through the far one.
    let near = thickness / 2.0 * cos.signum();
    let cell = |face: f32| {
        let along = x * cos + (face + x * sin) / cos * sin;
        (along + middle).floor().clamp(-1.0, width as f32) as isize
    };
    let (from, to) = (cell(near), cell(-near));
    let step = if to < from { -1 } else { 1 };
    let hit = (0..=(to - from).abs()).map(|i| from + i * step).find_map(|i| {
        let (ch, color) = (*row.get(usize::try_from(i).ok()?)?)?;
        Some((i, ch, color))
    });
    hit.map(|(i, ch, color)| {
        let side = match (i == from, cos > 0.0) {
            (false, _) => Side::Edge,
            (_, true) => Side::Front,
            (_, false) => Side::Back,
        };
        (ch, color, side)
    })
}

/// How characters look from behind.
struct Behind {
    /// Characters next to each other become one another.
    pairs: &'static str,
    /// The same for the dots of a braille character, by bit.
    dots: [(u32, u32); 4],
}

const MIRRORED: Behind = Behind {
    pairs: "()[]{}<>/\\`'▌▐▖▗▘▝▛▜▙▟▞▚╱╲╭╮╰╯┌┐└┘├┤╔╗╚╝╠╣",
    dots: [(0, 3), (1, 4), (2, 5), (6, 7)],
};
const UPSIDE_DOWN: Behind = Behind {
    pairs: "/\\.'`,^vMWbpdq▀▄▖▘▗▝▛▙▜▟▞▚╱╲╭╰╮╯┌└┐┘┬┴╔╚╗╝╦╩",
    dots: [(0, 6), (1, 2), (3, 7), (4, 5)],
};

impl Behind {
    fn of(&self, ch: char) -> char {
        if let braille @ 0x2800..=0x28ff = ch as u32 {
            let moved = |(a, b): (u32, u32)| (braille >> a & 1) << b | (braille >> b & 1) << a;
            return char::from_u32(0x2800 + self.dots.into_iter().map(moved).sum::<u32>()).unwrap_or(ch);
        }
        match self.pairs.chars().position(|c| c == ch) {
            Some(i) => self.pairs.chars().nth(i ^ 1).unwrap_or(ch),
            None => ch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned(text: &str, degrees: f32) -> String {
        thick(text, 3.0, degrees)
    }

    fn thick(text: &str, thickness: f32, degrees: f32) -> String {
        let row: Row = text.chars().map(|c| (c != ' ').then_some((c, None))).collect();
        let see = |x| look(&row, row.len(), thickness, x, degrees.to_radians());
        (0..row.len()).map(|x| see(x).map_or(' ', |(c, _, s)| if s == Side::Back { MIRRORED.of(c) } else { c })).collect()
    }

    #[test]
    fn front_and_back() {
        assert_eq!(turned("ab (cd", 0.0), "ab (cd");
        assert_eq!(turned("ab (cd", 180.0), "dc) ba");
        assert_eq!(turned("⡇▛⠁⣀", 180.0), "⣀⠈▜⢸");
    }

    #[test]
    fn from_the_side_only_the_thickness_is_left() {
        assert_eq!(turned("abcdefghi", 90.0), "   iii   ");
        assert_eq!(turned("abcdefghi", 270.0), "   aaa   ");
        assert_eq!(thick("abcdefghi", 5.0, 90.0), "  iiiii  ");
    }

    #[test]
    fn tumbling_turns_it_upside_down() {
        let art: Vec<Row> = ["/M", "⠁x", " ."].map(|r| r.chars().map(|c| (c != ' ').then_some((c, None))).collect()).into();
        let see = |degrees: f32| frame(&art, 2, Style::Tumble, 3.0, degrees.to_radians(), Depth::True);
        assert_eq!(see(0.0), ["/M", "⠁x", " ."]);
        assert_eq!(see(180.0), [" '", "⡀x", "\\W"]);
    }

    #[test]
    fn behind_twice_is_the_front_again() {
        for b in [MIRRORED, UPSIDE_DOWN] {
            for c in b.pairs.chars().chain('\u{2800}'..='\u{28ff}') {
                assert_eq!(b.of(b.of(c)), c);
            }
        }
    }

    #[test]
    fn values() {
        for (name, style) in STYLES {
            assert_eq!((Style::parse(name), style.name()), (Some(style), name));
        }
        assert_eq!(Spin::parse(" on "), Some(Spin::Endless));
        assert_eq!(Spin::parse("0"), Some(Spin::Off));
        assert_eq!(Spin::parse("3"), Some(Spin::Turns(3)));
        assert_eq!(Spin::parse("fast"), None);
        for v in ["on", "off", "3"] {
            assert_eq!(Spin::parse(v).unwrap().to_string(), v);
        }
    }
}
