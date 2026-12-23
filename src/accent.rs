//! The colours of the labels and bars.
use crate::flags::lift;
use crate::paint::{AMBER, Rgb, YELLOW, hex, mix};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Accent {
    /// Those of the pride flags, or amber without one.
    Flag,
    Amber,
    Own(Vec<Rgb>),
}

impl Accent {
    pub fn parse(text: &str) -> Option<Accent> {
        match text.trim() {
            "" => None,
            "flag" => Some(Accent::Flag),
            "amber" => Some(Accent::Amber),
            colors => colors.split_whitespace().map(hex).collect::<Option<_>>().map(Accent::Own),
        }
    }

    pub fn gradient(&self, flags: &[Vec<Rgb>]) -> Gradient {
        Gradient(match self {
            // Words and thin bars need more light than the logo.
            Accent::Flag => flags.iter().flatten().map(|&c| lift(c, 0.58)).collect(),
            Accent::Amber => vec![],
            Accent::Own(colors) => colors.clone(),
        })
    }
}

/// As written in the config file.
impl fmt::Display for Accent {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Accent::Flag => f.write_str("flag"),
            Accent::Amber => f.write_str("amber"),
            Accent::Own(colors) => {
                let codes: Vec<_> = colors.iter().map(|c| format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)).collect();
                f.write_str(&codes.join(" "))
            }
        }
    }
}

/// Colours that follow each other down the text and start over, or amber if there are none.
pub struct Gradient(Vec<Rgb>);

impl Gradient {
    /// The colour at a line and column of a text with this many lines. A shift of 1 is once all the way down.
    pub fn at(&self, line: usize, column: usize, lines: usize, shift: f32) -> Rgb {
        // Slightly slanted, so that it also shows within a word.
        const SLANT: f32 = 0.12;
        let n = self.0.len();
        if n == 0 {
            return mix(AMBER, YELLOW, (column as f32 - crate::LABEL_WIDTH as f32) / (crate::BAR_WIDTH - 1) as f32);
        }
        let place = (line as f32 + column as f32 * SLANT) / lines.max(1) as f32 - shift;
        let place = place.rem_euclid(1.0) * n as f32;
        let i = place as usize;
        mix(self.0[i % n], self.0[(i + 1) % n], place - i as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        for text in ["flag", "amber", "#ff0000 #00ff00"] {
            assert_eq!(Accent::parse(text).unwrap().to_string(), text);
        }
        for bad in ["", "red", "#ff0000 blue"] {
            assert_eq!(Accent::parse(bad), None);
        }
    }

    #[test]
    fn the_gradient_moves_down_and_repeats() {
        let (red, blue) = ((255, 0, 0), (0, 0, 255));
        let g = Accent::Own(vec![red, blue]).gradient(&[]);
        assert_eq!([0, 2, 4].map(|line| g.at(line, 0, 4, 0.0)), [red, blue, red]);
        assert_eq!(g.at(2, 0, 4, 0.5), red);
        assert_eq!(g.at(3, 5, 4, 0.0), g.at(3, 5, 4, 1.0));
    }

    #[test]
    fn dark_stripes_stay_readable() {
        let g = Accent::Flag.gradient(&[vec![(0, 0, 0)], vec![(255, 255, 255)]]);
        assert!(g.at(0, 0, 4, 0.0).0 > 140);
        assert_eq!(g.at(2, 0, 4, 0.0), (255, 255, 255));
    }

    #[test]
    fn without_a_flag_it_is_amber() {
        for g in [Accent::Flag.gradient(&[]), Accent::Amber.gradient(&[vec![(1, 2, 3)]])] {
            assert_eq!((g.at(5, 0, 9, 0.3), g.at(5, 24, 9, 0.3)), (AMBER, YELLOW));
        }
    }
}
