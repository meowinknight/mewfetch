//! Colours and the usage bars.
pub type Rgb = (u8, u8, u8);

/// "#rrggbb"
pub fn hex(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let v = u32::from_str_radix(digits, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Depth {
    None,
    Indexed,
    True,
}

pub const AMBER: Rgb = (232, 146, 12);
pub const YELLOW: Rgb = (252, 218, 40);
pub const CREAM: Rgb = (255, 246, 214);
pub const GREY: Rgb = (128, 128, 136);
const TRACK: Rgb = (62, 62, 70);
const RED: Rgb = (240, 72, 60);

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

/// Nearest colour in the 256-colour palette's cube or grey ramp.
fn indexed((r, g, b): Rgb) -> u8 {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let near = |v: u8| (0..6).min_by_key(|&i| STEPS[i].abs_diff(v)).unwrap_or(0);
    let dist = |c: Rgb| [(c.0, r), (c.1, g), (c.2, b)].iter().map(|&(x, y)| (x.abs_diff(y) as u32).pow(2)).sum::<u32>();
    let (i, j, k) = (near(r), near(g), near(b));
    let grey = ((r as u32 + g as u32 + b as u32) / 3).saturating_sub(3).min(235) / 10;
    let level = (8 + grey * 10) as u8;
    if dist((level, level, level)) < dist((STEPS[i], STEPS[j], STEPS[k])) {
        232 + grey as u8
    } else {
        (16 + 36 * i + 6 * j + k) as u8
    }
}

impl Depth {
    fn code(self, c: Rgb) -> String {
        match self {
            Depth::None => String::new(),
            Depth::Indexed => format!("\x1b[38;5;{}m", indexed(c)),
            Depth::True => format!("\x1b[38;2;{};{};{}m", c.0, c.1, c.2),
        }
    }

    pub fn fg(self, c: Rgb, text: &str) -> String {
        if self == Depth::None { text.into() } else { format!("{}{text}\x1b[39m", self.code(c)) }
    }

    /// Characters with a colour each; None is the terminal's own. Neighbours share one colour code.
    pub fn cells(self, cells: impl Iterator<Item = (char, Option<Rgb>)>) -> String {
        let mut runs: Vec<(Option<Rgb>, String)> = vec![];
        for (ch, color) in cells {
            match runs.last_mut() {
                Some((c, text)) if *c == color => text.push(ch),
                _ => runs.push((color, ch.into())),
            }
        }
        runs.into_iter().map(|(c, text)| c.map_or(text.clone(), |c| self.fg(c, &text))).collect()
    }

    pub fn bold(self, text: &str) -> String {
        if self == Depth::None { text.into() } else { format!("\x1b[1m{text}\x1b[22m") }
    }

    /// Text that runs through the given colours from left to right.
    pub fn gradient(self, stops: &[Rgb], text: &str) -> String {
        let last = text.chars().count().saturating_sub(1).max(1) as f32;
        text.chars()
            .enumerate()
            .map(|(i, ch)| {
                let at = i as f32 / last * (stops.len() - 1) as f32;
                let s = (at as usize).min(stops.len() - 2);
                self.fg(mix(stops[s], stops[s + 1], at - s as f32), &ch.to_string())
            })
            .collect()
    }

    /// The eight colours of the terminal's own theme.
    pub fn palette(self) -> String {
        if self == Depth::None {
            return String::new();
        }
        (0..8).map(|c| format!("\x1b[{}m●\x1b[39m ", if c == 0 { 90 } else { 30 + c })).collect()
    }

    /// A bar in half-cell steps. It turns red as it nears full.
    pub fn bar(self, ratio: f32, width: usize) -> String {
        let ratio = ratio.clamp(0.0, 1.0);
        let mut halves = (ratio * width as f32 * 2.0).round() as usize;
        if ratio > 0.0 {
            halves = halves.max(1);
        }
        if self == Depth::None {
            let full = halves.div_ceil(2);
            return format!("[{}{}]", "#".repeat(full), "-".repeat(width - full));
        }
        let danger = (ratio - 0.75) / 0.2;
        (0..width)
            .map(|i| {
                let t = i as f32 / (width - 1).max(1) as f32;
                let c = mix(mix(AMBER, YELLOW, t), RED, danger);
                match halves.saturating_sub(i * 2) {
                    0 => self.fg(TRACK, "━"),
                    1 => self.fg(c, "╸"),
                    _ => self.fg(c, "━"),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_bars_keep_their_width() {
        for r in [0.0, 0.001, 0.5, 0.99, 1.0, 7.0] {
            assert_eq!(Depth::None.bar(r, 20).len(), 22);
        }
    }

    #[test]
    fn indexed_colours() {
        assert_eq!(indexed((255, 0, 0)), 196);
        assert_eq!(indexed((0, 0, 0)), 16);
        assert_eq!(indexed((128, 128, 128)), 244);
    }
}
