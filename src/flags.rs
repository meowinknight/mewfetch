//! Pride flags, as stripes from top to bottom. A repeated colour is a wider stripe.
use crate::paint::{Depth, Rgb, mix};

pub struct Flag {
    pub name: &'static str,
    aliases: &'static [&'static str],
    stripes: &'static [u32],
}

const fn flag(name: &'static str, aliases: &'static [&'static str], stripes: &'static [u32]) -> Flag {
    Flag { name, aliases, stripes }
}

pub const FLAGS: &[Flag] = &[
    flag("rainbow", &["pride"], &[0xe50000, 0xff8d00, 0xffee00, 0x028121, 0x004cff, 0x770088]),
    flag("transgender", &["trans"], &[0x55cdfc, 0xf7a8b8, 0xffffff, 0xf7a8b8, 0x55cdfc]),
    flag("nonbinary", &["non-binary", "enby", "nb"], &[0xfcf431, 0xfcfcfc, 0x9d59d2, 0x282828]),
    flag("agender", &[], &[0x000000, 0xbababa, 0xffffff, 0xbaf484, 0xffffff, 0xbababa, 0x000000]),
    flag("genderfluid", &[], &[0xfe76a2, 0xffffff, 0xbf12d7, 0x000000, 0x303cbe]),
    flag("genderqueer", &[], &[0xb57edc, 0xffffff, 0x4a8123]),
    flag("bigender", &[], &[0xc479a2, 0xeda5cd, 0xd6c7e8, 0xffffff, 0xd6c7e8, 0x9ac7e8, 0x6d82d1]),
    flag("demigirl", &[], &[0x7f7f7f, 0xc4c4c4, 0xfdadc8, 0xffffff, 0xfdadc8, 0xc4c4c4, 0x7f7f7f]),
    flag("demiboy", &[], &[0x7f7f7f, 0xc4c4c4, 0x9dd7ea, 0xffffff, 0x9dd7ea, 0xc4c4c4, 0x7f7f7f]),
    flag("lesbian", &[], &[0xd62800, 0xff9b56, 0xffffff, 0xd462a6, 0xa40062]),
    flag("gay", &["mlm"], &[0x078d70, 0x98e8c1, 0xffffff, 0x7bade2, 0x3d1a78]),
    flag("bisexual", &["bi"], &[0xd60270, 0xd60270, 0x9b4f96, 0x0038a8, 0x0038a8]),
    flag("pansexual", &["pan"], &[0xff1c8d, 0xffd700, 0x1ab3ff]),
    flag("asexual", &["ace"], &[0x000000, 0xa4a4a4, 0xffffff, 0x810081]),
    flag("aromantic", &["aro"], &[0x3ba740, 0xa8d47a, 0xffffff, 0xababab, 0x000000]),
    flag("aroace", &[], &[0xe28c00, 0xeccd00, 0xffffff, 0x62aedc, 0x203856]),
];

pub fn find(name: &str) -> Option<&'static Flag> {
    let name = name.trim().to_lowercase();
    FLAGS.iter().find(|f| f.name == name || f.aliases.contains(&name.as_str()))
}

impl Flag {
    /// The stripes, with the dark ones lifted so they show on a dark terminal.
    pub fn colors(&self) -> Vec<Rgb> {
        self.stripes.iter().map(|&v| lift(((v >> 16) as u8, (v >> 8) as u8, v as u8))).collect()
    }
}

impl Flag {
    /// The stripes side by side, for lists.
    pub fn swatch(&self, d: Depth) -> String {
        if d == Depth::None { String::new() } else { self.colors().iter().map(|&c| d.fg(c, "██")).collect() }
    }
}

fn luma((r, g, b): Rgb) -> f32 {
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0
}

fn lift(c: Rgb) -> Rgb {
    const MIN: f32 = 0.36;
    let l = luma(c);
    if l < MIN { mix(c, (255, 255, 255), (MIN - l) / (1.0 - l)) } else { c }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_aliases() {
        assert_eq!(find("Enby").unwrap().name, "nonbinary");
        assert!(find("nope").is_none());
        for f in FLAGS {
            for n in f.aliases.iter().chain([&f.name]) {
                assert_eq!(find(n).unwrap().name, f.name);
            }
        }
    }

    #[test]
    fn every_stripe_is_visible() {
        for f in FLAGS {
            assert!(f.colors().len() > 1);
            assert!(f.colors().into_iter().all(|c| luma(c) > 0.35), "{}", f.name);
        }
    }
}
