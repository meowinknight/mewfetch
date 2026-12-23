//! The spinning logo: the ASCII art as a solid a few characters thick, turning around its middle.
use crate::logo::{Config, Logo};
use crate::paint::{Depth, GREY, Rgb, mix};
use crate::sys;
use std::f32::consts::TAU;
use std::fmt;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

/// Allowed seconds per turn, and thickness in characters.
pub const TIMES: RangeInclusive<f32> = 0.5..=60.0;
pub const DEPTHS: RangeInclusive<u32> = 1..=10;
const FRAME: Duration = Duration::from_millis(33);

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

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Front,
    Back,
    Edge,
}

/// One row of the art: a character and its colour, or air.
type Row = Vec<Option<(char, Option<Rgb>)>>;

/// Spins the logo already on screen until it is done, then leaves it facing front.
/// The cursor is `up` lines below the logo's first line, and `width` is that of everything printed.
pub fn run(logo: &Logo, d: Depth, stripes: Option<&[Rgb]>, config: &Config, up: usize, width: usize) {
    let spin = config.spin;
    let fits = || sys::size().is_some_and(|(columns, rows)| width <= columns && up < rows);
    if spin == Spin::Off || !fits() {
        return;
    }
    let Some(keys) = sys::Keys::watch() else { return };
    let art = logo.cells(stripes);
    let draw = |lines: &[String], before: &str, after: &str| {
        // ?2026 asks the terminal to show the frame in one go.
        let mut out = format!("{before}\x1b[?2026h\x1b[{up}A");
        for line in lines {
            out += &format!("\r{line}\n");
        }
        if up > lines.len() {
            out += &format!("\x1b[{}B", up - lines.len());
        }
        out += &format!("\r\x1b[?2026l{after}");
        let mut stdout = io::stdout().lock();
        stdout.write_all(out.as_bytes()).and_then(|_| stdout.flush())
    };

    let start = Instant::now();
    let mut resized = false;
    while !keys.pressed(FRAME) {
        let turns = start.elapsed().as_secs_f32() / config.spin_time;
        if matches!(spin, Spin::Turns(n) if turns >= n as f32) {
            break;
        }
        // Once lines have wrapped there is no telling where the logo is.
        resized = !fits();
        if resized || draw(&frame(&art, logo.width, config.spin_depth as f32, turns.fract() * TAU, d), "\x1b[?25l", "").is_err() {
            break;
        }
    }
    if resized {
        let _ = io::stdout().write_all(b"\x1b[?25h");
    } else {
        let _ = draw(&logo.paint(d, stripes), "", "\x1b[?25h");
    }
}

/// The art turned by `angle`, seen from the front without perspective.
fn frame(art: &[Row], width: usize, thickness: f32, angle: f32, d: Depth) -> Vec<String> {
    let facing = angle.cos().abs();
    art.iter()
        .map(|row| {
            // Neighbours of the same colour share one colour code.
            let mut runs: Vec<(Option<Rgb>, String)> = vec![];
            for x in 0..width {
                let (ch, color) = match look(row, width, thickness, x, angle) {
                    None => (' ', None),
                    Some((ch, color, Side::Edge)) => (ch, Some(mix((0, 0, 0), color.unwrap_or(GREY), 0.5))),
                    Some((ch, color, side)) => (
                        if side == Side::Back { mirror(ch) } else { ch },
                        color.map(|c| mix((0, 0, 0), c, 0.6 + 0.4 * facing)),
                    ),
                };
                match runs.last_mut() {
                    Some((c, text)) if *c == color => text.push(ch),
                    _ => runs.push((color, ch.into())),
                }
            }
            runs.into_iter().map(|(c, text)| c.map_or(text.clone(), |c| d.fg(c, &text))).collect()
        })
        .collect()
}

/// What is seen in screen column `x`: follows the line of sight through the row, nearest first.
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

/// The character as seen from behind.
fn mirror(ch: char) -> char {
    const PAIRS: &str = "()[]{}<>/\\`'▌▐▖▗▘▝▛▜▙▟▞▚╱╲╭╮╰╯┌┐└┘├┤╔╗╚╝╠╣";
    // Braille: dots 1237 are the left column and 4568 the right one.
    if let dots @ 0x2800..=0x28ff = ch as u32 {
        let (left, right) = (dots & 0x47, dots & 0xb8);
        let to_right = (left & 7) << 3 | (left & 0x40) << 1;
        let to_left = (right & 0x38) >> 3 | (right & 0x80) >> 1;
        return char::from_u32(0x2800 | to_right | to_left).unwrap_or(ch);
    }
    match PAIRS.chars().position(|c| c == ch) {
        Some(i) => PAIRS.chars().nth(i ^ 1).unwrap_or(ch),
        None => ch,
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
        (0..row.len()).map(|x| see(x).map_or(' ', |(c, _, s)| if s == Side::Back { mirror(c) } else { c })).collect()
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
    fn values() {
        assert_eq!(Spin::parse(" on "), Some(Spin::Endless));
        assert_eq!(Spin::parse("0"), Some(Spin::Off));
        assert_eq!(Spin::parse("3"), Some(Spin::Turns(3)));
        assert_eq!(Spin::parse("fast"), None);
        for v in ["on", "off", "3"] {
            assert_eq!(Spin::parse(v).unwrap().to_string(), v);
        }
    }
}
