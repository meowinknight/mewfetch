//! Pride flags, as stripes from top to bottom. A repeated colour is a wider stripe.
use crate::paint::{Depth, Rgb, hex, mix};
use crate::sys;
use std::borrow::Cow;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Flag {
    pub name: Cow<'static, str>,
    aliases: &'static [&'static str],
    stripes: Cow<'static, [u32]>,
}

const fn flag(name: &'static str, aliases: &'static [&'static str], stripes: &'static [u32]) -> Flag {
    Flag { name: Cow::Borrowed(name), aliases, stripes: Cow::Borrowed(stripes) }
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

/// Colours of the user's own: "#rrggbb #rrggbb", with "name: " before them if it has one.
fn own(text: &str) -> Option<Flag> {
    let (name, colors) = text.split_once(':').unwrap_or(("", text));
    let code = |c| hex(c).map(|(r, g, b)| u32::from_be_bytes([0, r, g, b]));
    let mut stripes: Vec<u32> = colors.split_whitespace().map(code).collect::<Option<_>>()?;
    if stripes.len() == 1 {
        stripes.push(stripes[0]);
    }
    let name = if name.trim().is_empty() { OWN } else { name.trim() };
    (!stripes.is_empty()).then(|| Flag { name: name.to_string().into(), aliases: &[], stripes: stripes.into() })
}

/// What a flag without a name is called.
const OWN: &str = "custom";

/// The flags asked for, which may be none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pride(Vec<Item>);

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Random,
    Flag(Flag),
}

impl Pride {
    /// "none", or with commas between them: names, "random" and colours.
    pub fn parse(text: &str) -> Option<Pride> {
        if text.trim() == "none" {
            return Some(Pride::default());
        }
        let item = |t: &str| match t.trim() {
            "random" => Some(Item::Random),
            t if t.contains('#') => own(t).map(Item::Flag),
            t => find(t).cloned().map(Item::Flag),
        };
        text.split(',').map(item).collect::<Option<_>>().map(Pride)
    }

    /// Picks the random ones, different from the others while there are enough.
    pub fn flags(&self) -> Vec<Flag> {
        let mut out: Vec<Flag> = vec![];
        for item in &self.0 {
            out.push(match item {
                Item::Flag(f) => f.clone(),
                Item::Random => {
                    let taken = |f: &&Flag| out.contains(f) || self.0.contains(&Item::Flag((*f).clone()));
                    let left: Vec<_> = FLAGS.iter().filter(|f| !taken(f)).collect();
                    let from = if left.is_empty() { FLAGS.iter().collect() } else { left };
                    from[sys::random(from.len())].clone()
                }
            });
        }
        out
    }
}

/// As written in the config file.
impl fmt::Display for Pride {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let item = |i: &Item| match i {
            Item::Random => "random".to_string(),
            Item::Flag(f) if FLAGS.contains(f) => f.name.to_string(),
            Item::Flag(f) => {
                let colors: Vec<_> = f.stripes.iter().map(|c| format!("#{c:06x}")).collect();
                let name = if f.name == OWN { String::new() } else { format!("{}: ", f.name) };
                name + &colors.join(" ")
            }
        };
        let text = self.0.iter().map(item).collect::<Vec<_>>().join(", ");
        f.write_str(if text.is_empty() { "none" } else { &text })
    }
}

impl Flag {
    /// The stripes, with the dark ones lifted so they show on a dark terminal.
    pub fn colors(&self) -> Vec<Rgb> {
        self.stripes.iter().map(|&v| lift(((v >> 16) as u8, (v >> 8) as u8, v as u8), 0.36)).collect()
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

/// The colour, made lighter if it is darker than this (0 to 1).
pub fn lift(c: Rgb, min: f32) -> Rgb {
    let l = luma(c);
    if l < min { mix(c, (255, 255, 255), (min - l) / (1.0 - l)) } else { c }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_aliases() {
        assert_eq!(find("Enby").unwrap().name, "nonbinary");
        assert!(find("nope").is_none());
        for f in FLAGS {
            for n in f.aliases.iter().copied().chain([&*f.name]) {
                assert_eq!(find(n).unwrap().name, f.name);
            }
        }
    }

    #[test]
    fn several_flags_and_own_ones() {
        let text = |t| Pride::parse(t).map(|p| p.to_string());
        assert_eq!(text("enby,  lesbian").unwrap(), "nonbinary, lesbian");
        assert_eq!(text("none").unwrap(), "none");
        assert_eq!(text("cat: #FF0000 #00ff00, random, #0000ff #ffffff").unwrap(), "cat: #ff0000 #00ff00, random, #0000ff #ffffff");
        for bad in ["", "enby, nope", "enby,", "#ff000", "x: #gg0000", "cat:", "cat #ff0000"] {
            assert_eq!(text(bad), None, "{bad}");
        }
        let flags = Pride::parse("#ff0000, cat: #ffffff #ff0000").unwrap().flags();
        assert_eq!((&*flags[0].name, flags[0].colors().len(), &*flags[1].name), ("custom", 2, "cat"));
    }

    #[test]
    fn random_flags_differ() {
        for _ in 0..50 {
            let f = Pride::parse("random, trans, random").unwrap().flags();
            assert!(f[0] != f[1] && f[1] != f[2] && f[0] != f[2]);
        }
        assert_eq!(Pride::parse(&["random"; 20].join(",")).unwrap().flags().len(), 20);
    }

    #[test]
    fn every_stripe_is_visible() {
        for f in FLAGS {
            assert!(f.colors().len() > 1);
            assert!(f.colors().into_iter().all(|c| luma(c) > 0.35), "{}", f.name);
        }
    }
}
