mod accent;
mod distros;
mod flags;
mod info;
mod logo;
mod paint;
mod rows;
mod setup;
mod spin;
mod sys;

use accent::Gradient;
use distros::Choice;
use flags::{Flag, Pride};
use info::Usage;
use paint::{AMBER, CREAM, Depth, GREY, Rgb, YELLOW};
use rows::Rows;
use spin::{Scene, Spin, Style};
use std::io::{IsTerminal, Write};
use std::{env, process, thread};

const HELP: &str = "\
mewfetch - a good-looking system fetch

Usage: mewfetch [OPTIONS]

Options:
  -c, --config     Choose all of these and save them; also asked on the first start
      --logo NAME  Logo of a distribution, 'auto' for this one, 'random',
                   or 'default' for your own logo.txt
      --logos      List the logos
      --flag NAME  Logo and title in the colours of a pride flag, 'random' or 'none'.
                   Several: 'trans, lesbian'. Your own: 'name: #ff0000 #ffffff'
      --flags      List the flags
      --accent COLOURS
                   Labels and bars: 'flag', 'amber' or your own, such as '#ff0000 #ffffff'
      --spin [N]   Spin the logo until a key is pressed, or for N turns; 'off' keeps it still
      --spin-style STYLE
                   turn, swing or tumble
      --spin-time SECONDS
                   Time for one turn
      --spin-depth N
                   Thickness of the spinning logo in characters
      --rows LIST  Rows of text, such as 'kernel, cpu / memory'; 'all' for every row
      --no-logo    Only the text
      --color      Colours and logo even when the output is not a terminal
      --plain      No colours and no logo
  -h, --help       Print help
  -V, --version    Print version";

const LABEL_WIDTH: usize = 9;
const BAR_WIDTH: usize = 16;
/// Columns left of the text when there is no logo, and between logo and text.
const MARGIN: usize = 1;
const GAP: usize = 2;

fn main() {
    let (mut logo, mut color, mut plain) = (true, false, false);
    let (mut flag, mut list): (Option<Pride>, bool) = (None, false);
    let mut setup = false;
    let mut spin = None;
    let (mut distro, mut list_logos): (Option<Choice>, bool) = (None, false);
    let mut others: Vec<(String, String)> = vec![];
    let mut args = env::args().skip(1).peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--flag" => flag = Some(flag_arg(args.next().as_deref())),
            a if a.starts_with("--flag=") => flag = Some(flag_arg(a.strip_prefix("--flag="))),
            "--flags" => list = true,
            "--logo" => distro = Some(logo_arg(args.next().as_deref())),
            a if a.starts_with("--logo=") => distro = Some(logo_arg(a.strip_prefix("--logo="))),
            "--logos" => list_logos = true,
            // The value is optional, so the next argument is only taken if it is one.
            "--spin" => {
                let value = args.peek().and_then(|a| Spin::parse(a));
                if value.is_some() {
                    args.next();
                }
                spin = Some(value.unwrap_or(Spin::Endless));
            }
            a if a.starts_with("--spin=") => {
                let value = &a["--spin=".len()..];
                spin = Some(Spin::parse(value).unwrap_or_else(|| {
                    eprintln!("mewfetch: --spin takes on, off or a number of turns, not '{value}'");
                    process::exit(2)
                }));
            }
            "-c" | "--config" => setup = true,
            a if ["--accent", "--spin-style", "--spin-time", "--spin-depth", "--rows"].contains(&a.split('=').next().unwrap_or(a)) => {
                let (key, value) = match a.split_once('=') {
                    Some((key, value)) => (key, value.to_string()),
                    None => (a, args.next().unwrap_or_default()),
                };
                let key = key.trim_start_matches('-');
                if logo::Config::default().set(key, &value).is_none() {
                    eprintln!("mewfetch: --{key} does not take '{value}' (see --help)");
                    process::exit(2);
                }
                others.push((key.to_string(), value));
            }
            "--no-logo" => logo = false,
            "--color" => color = true,
            "--plain" => plain = true,
            "-h" | "--help" => return println!("{HELP}"),
            "-V" | "--version" => return println!("mewfetch {}", env!("CARGO_PKG_VERSION")),
            other => {
                eprintln!("mewfetch: unknown option '{other}' (see --help)");
                process::exit(2);
            }
        }
    }

    let set = |k: &str| env::var_os(k).is_some_and(|v| !v.is_empty());
    let depth = if plain || !color && (set("NO_COLOR") || !std::io::stdout().is_terminal()) {
        Depth::None
    } else if matches!(env::var("COLORTERM").as_deref(), Ok("truecolor" | "24bit")) {
        Depth::True
    } else {
        Depth::Indexed
    };

    if list_logos {
        let out = distros::columns(&distros::all().collect::<Vec<_>>(), sys::columns());
        let _ = std::io::stdout().write_all(out.as_bytes());
        return;
    }

    if list {
        let mut out = String::new();
        for f in flags::FLAGS {
            out += format!("{:<13}{}", f.name, f.swatch(depth)).trim_end();
            out.push('\n');
        }
        let _ = std::io::stdout().write_all(out.as_bytes());
        return;
    }

    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    if setup && !interactive {
        eprintln!("mewfetch: --config needs a terminal");
        process::exit(2);
    }
    // Options mean the caller knows what it wants, so only a bare `mewfetch` counts as a first start.
    let first = || env::args().len() == 1 && logo::config_path("config").is_some_and(|p| matches!(p.try_exists(), Ok(false)));
    if (setup || interactive && first())
        && let Err(e) = setup::run(depth)
    {
        eprintln!("mewfetch: setup: {e}");
        if setup {
            process::exit(1);
        }
    }

    let mut config = logo::config();
    config.spin = spin.unwrap_or(config.spin);
    config.logo = distro.unwrap_or(config.logo);
    config.flag = flag.unwrap_or(config.flag);
    for (key, value) in others {
        config.set(&key, &value);
    }
    let flags = config.flag.flags();
    let stripes: Vec<_> = flags.iter().map(Flag::colors).collect();
    let title = if stripes.is_empty() { vec![AMBER, YELLOW, CREAM] } else { stripes.concat() };

    let columns = sys::columns().unwrap_or(usize::MAX);
    let accent = config.accent.gradient(&stripes);
    let live = || text(depth, &title, &config.rows, &flags);
    let paint = |lines: &[Line], shift: f32| paint(lines, depth, &accent, shift);
    let lines = live();
    let text = paint(&lines, 0.0);
    let width = text.iter().map(|l| visible_width(l)).max().unwrap_or(0);
    // In a window too narrow for both, the text wins.
    let logo = (logo && depth != Depth::None)
        .then(|| {
            // Some logos are huge, so a random one gets a few tries to fit.
            let tries = if config.logo == Choice::Random { 50 } else { 1 };
            let mut logos = (0..tries).map(|_| logo::load(config.logo.distro(), config.colors));
            logos.find(|l| l.width + GAP + width <= columns)
        })
        .flatten();
    // A logo that turns around shows one flag at a time.
    let turning = interactive && config.spin != Spin::Off && config.spin_style != Style::Swing;
    let front = if turning { &stripes[..stripes.len().min(1)] } else { &stripes[..] };
    let (art, size) = logo.as_ref().map_or((vec![], 0), |l| (l.paint(depth, front), l.width));

    let mut out = String::from("\n");
    let rows = text.len().max(art.len());
    let (art_top, text_top) = ((rows - art.len()) / 2, (rows - text.len()) / 2);
    for i in 0..rows {
        let left = match i.checked_sub(art_top).and_then(|i| art.get(i)) {
            Some(l) => l.clone() + &" ".repeat(GAP),
            None if size > 0 => " ".repeat(size + GAP),
            None => " ".repeat(MARGIN),
        };
        let line = i.checked_sub(text_top).and_then(|i| text.get(i)).map_or("", |s| s);
        let line = format!("{left}{line}");
        out += line.trim_end();
        out.push('\n');
    }
    out.push('\n');
    // A closed pipe (mewfetch | head) is not worth a panic.
    let _ = std::io::stdout().write_all(out.as_bytes());

    if let Some(logo) = logo.filter(|_| interactive) {
        let (flags, config) = (&stripes[..], &config);
        let scene = Scene { logo: &logo, depth, flags, config, rows, art_top, text_top, left: size + GAP };
        spin::run(&scene, lines, live, paint);
    }
}

/// The flags named on the command line; 'none' turns off those in the config.
fn flag_arg(text: Option<&str>) -> Pride {
    let text = text.unwrap_or("");
    Pride::parse(text).unwrap_or_else(|| {
        eprintln!("mewfetch: unknown flag '{text}' (see --flags)");
        process::exit(2)
    })
}

/// The logo named on the command line.
fn logo_arg(name: Option<&str>) -> Choice {
    let name = name.unwrap_or("");
    Choice::parse(name).unwrap_or_else(|| {
        eprintln!("mewfetch: unknown logo '{name}' (see --logos)");
        let similar = distros::search(name);
        if !name.is_empty() && !similar.is_empty() {
            eprint!("Similar:\n{}", distros::columns(&similar, None));
        }
        process::exit(2)
    })
}

/// A line of text whose label and bar get their colours later, as those can move.
#[derive(Clone)]
enum Line {
    Text(String),
    Row(&'static str, String),
    /// How full, and the numbers behind the bar.
    Bar(&'static str, f32, String),
}

fn paint(lines: &[Line], d: Depth, accent: &Gradient, shift: f32) -> Vec<String> {
    let color = |line, column| accent.at(line, column, lines.len(), shift);
    let label = |line, name: &str| {
        d.cells(format!("{name:<LABEL_WIDTH$}").chars().enumerate().map(|(x, ch)| (ch, Some(color(line, x)))))
    };
    let one = |(y, line): (usize, &Line)| match line {
        Line::Text(text) => text.clone(),
        Line::Row(name, value) => label(y, name) + value,
        Line::Bar(name, ratio, numbers) => {
            label(y, name) + &d.bar(*ratio, BAR_WIDTH, |x| color(y, LABEL_WIDTH + x)) + numbers
        }
    };
    lines.iter().enumerate().map(one).collect()
}

fn text(d: Depth, title_colors: &[Rgb], rows: &Rows, flags: &[Flag]) -> Vec<Line> {
    let wanted = |name: &str| rows.iter().flatten().any(|r| *r == name);
    // The package database is the only slow source, so it gets its own thread.
    let mut packages = wanted("packages").then(|| thread::spawn(info::packages));
    let (shell, terminal) = if wanted("shell") || wanted("terminal") { info::session() } else { (None, None) };
    let gpu = if wanted("gpu") || wanted("vram") { info::gpu() } else { None };

    let title = format!("{}@{}", info::user(), info::host());
    let mut subtitle = info::os();
    if let Some(up) = info::uptime() {
        subtitle += &format!(" · up {up}");
    }
    let mut lines = vec![Line::Text(d.bold(&d.gradient(title_colors, &title))), Line::Text(d.fg(GREY, &subtitle))];

    let warm = |text: String, temp: Option<u32>| match temp {
        Some(t) => text + &d.fg(GREY, &format!(" · {t}°C")),
        None => text,
    };
    let bar = |name, usage: Option<&Usage>| {
        let u = usage.filter(|u| u.total > 0)?;
        let numbers = format!("  {} / {} GiB", gib(u.used), gib(u.total));
        Some(Line::Bar(name, u.used as f32 / u.total as f32, d.fg(GREY, &numbers)))
    };
    let mut row = |name: &'static str| {
        let value = match name {
            "kernel" => info::kernel(),
            "packages" => packages.take().and_then(|p| p.join().ok().flatten()).map(|(all, source)| match source {
                0 => all.to_string(),
                n => format!("{all}{}", d.fg(GREY, &format!(" · {n} built from source"))),
            }),
            "desktop" => info::desktop(),
            "terminal" => terminal.clone(),
            "shell" => shell.clone(),
            "pride" => {
                let names: Vec<_> = flags.iter().map(|f| &*f.name).collect();
                return (!names.is_empty()).then(|| Line::Row("pride:", names.join(", ")));
            }
            "board" => info::board(),
            "cpu" => info::cpu().map(|(name, temp)| warm(name, temp)),
            "gpu" => gpu.as_ref().map(|g| warm(g.name.clone(), g.temp)),
            "display" => info::display(),
            "memory" => return bar(name, info::memory().as_ref()),
            "vram" => return bar(name, gpu.as_ref().and_then(|g| g.vram.as_ref())),
            "disk" => return bar(name, info::disk().as_ref()),
            "palette" => return (d != Depth::None).then(|| Line::Text(d.palette())),
            _ => None,
        };
        value.map(|v| Line::Row(name, v))
    };
    for group in rows {
        let group: Vec<_> = group.iter().filter_map(|name| row(name)).collect();
        if !group.is_empty() {
            lines.push(Line::Text(String::new()));
            lines.extend(group);
        }
    }
    lines
}

/// Characters in a line, not counting colour codes.
fn visible_width(line: &str) -> usize {
    let codes = line.split('\x1b').skip(1).map(|s| s.find('m').map_or(0, |i| i + 2)).sum::<usize>();
    line.chars().count() - codes
}

/// One decimal while it matters: 2.6, 31, 400.
fn gib(bytes: u64) -> String {
    let g = bytes as f64 / (1u64 << 30) as f64;
    if g < 9.95 { format!("{g:.1}") } else { format!("{g:.0}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_codes_take_no_room() {
        assert_eq!(visible_width("1920×1080"), 9);
        assert_eq!(visible_width(&Depth::True.fg(AMBER, "━━ m")), 4);
        assert_eq!(visible_width(&Depth::Indexed.bold("memory")), 6);
    }

    #[test]
    fn sizes() {
        assert_eq!(gib(2_800_000_000), "2.6");
        assert_eq!(gib(400 << 30), "400");
    }
}
