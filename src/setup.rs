//! The questions asked by --config and on the first start.
use crate::distros::{self, Choice};
use crate::flags::{self, FLAGS, Flag};
use crate::logo::{self, Config, Logo};
use crate::paint::Depth;
use crate::rows;
use crate::spin::Spin;
use crate::sys;
use std::io::{self, Write};
use std::{fs, path::PathBuf};

/// Asks for every setting but the colours and saves them in the config file. Other lines in the file are kept.
pub fn run(d: Depth) -> io::Result<()> {
    let path = logo::config_path("config").ok_or_else(|| io::Error::other("no home folder"))?;
    let old = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => logo::CONFIG.to_string(),
        Err(e) => return Err(e),
    };
    let mut config = Config::default();
    logo::parse_config(logo::CONFIG, &mut config);
    logo::parse_config(&old, &mut config);

    println!("\n{}", d.bold("mewfetch setup"));
    let Some(choice) = ask_logo(d, &config)? else { return cancelled() };

    println!("\nPick a pride flag for the logo and title:\n");
    println!("   0  none");
    for (i, f) in FLAGS.iter().enumerate() {
        println!("{}", format!("{:>4}  {:<13}{}", i + 1, f.name, f.swatch(d)).trim_end());
    }

    let current = config.flag.map_or("none", |f| f.name);
    println!("\nCurrent: {current}");
    let art = logo::load(choice.distro(), config.colors);
    let flag = loop {
        let Some(answer) = ask("\nNumber or name [0]: ")? else { return cancelled() };
        let Some(flag) = choose(&answer) else {
            println!("There is no flag '{answer}'.");
            continue;
        };
        show(&art, d, flag);
        let name = flag.map_or("none", |f| f.name);
        let Some(answer) = ask(&format!("\nUse {name}? [Y/n]: "))? else { return cancelled() };
        if matches!(answer.to_lowercase().as_str(), "" | "y" | "yes") {
            break name;
        }
    };
    println!("\nSpin the logo? on (until a key is pressed), a number of turns, or off.");
    let spin = loop {
        let Some(answer) = ask(&format!("Spin [{}]: ", config.spin))? else { return cancelled() };
        match answer.to_lowercase().as_str() {
            "" => break config.spin,
            "y" | "yes" => break Spin::Endless,
            "n" | "no" => break Spin::Off,
            a => match Spin::parse(a) {
                Some(spin) => break spin,
                None => println!("'{answer}' is not on, off or a number."),
            },
        }
    };
    let mut settings = vec![("logo", choice.name().to_string()), ("flag", flag.to_string()), ("spin", spin.to_string())];
    if spin != Spin::Off {
        println!();
        let (time, depth) = (config.spin_time.to_string(), config.spin_depth.to_string());
        for (key, question, now) in [
            ("spin-time", "Seconds for one turn, 0.5 to 60", time),
            ("spin-depth", "Thickness in characters, 1 to 10", depth),
        ] {
            let Some(value) = ask_setting(&mut config, key, question, &now)? else { return cancelled() };
            settings.push((key, value));
        }
    }
    println!("\nWhich rows of text, in which order? A / makes an empty line; all brings every row back.");
    println!("Now: {}", rows::write(&config.rows));
    let now = rows::write(&config.rows);
    let Some(rows) = ask_setting(&mut config, "rows", "Rows, or Enter to keep them", "")? else { return cancelled() };
    settings.push(("rows", if rows.is_empty() { now } else { rows::write(&config.rows) }));

    let text = settings.iter().fold(old, |text, (key, value)| set(&text, key, value));
    save(&path, &text)?;
    println!("Saved to {}. Change it any time with mewfetch --config.", path.display());
    Ok(())
}

/// Asks until the answer is a value for this setting. Nothing keeps the one it has, which is returned.
fn ask_setting(config: &mut Config, key: &str, question: &str, now: &str) -> io::Result<Option<String>> {
    let hint = if now.is_empty() { String::new() } else { format!(" [{now}]") };
    loop {
        let Some(answer) = ask(&format!("{question}{hint}: "))? else { return Ok(None) };
        if answer.is_empty() {
            return Ok(Some(now.to_string()));
        }
        if config.set(key, &answer).is_some() {
            return Ok(Some(answer));
        }
        println!("'{answer}' does not work here.");
    }
}

/// The chosen logo; None at the end of input.
fn ask_logo(d: Depth, config: &Config) -> io::Result<Option<Choice>> {
    println!("\nWhich logo? 'auto' is this system's, 'default' is your own logo.txt.");
    println!("There are {} more: type a name or a part of one to search, or ? to list them.", distros::all().count());
    loop {
        let Some(answer) = ask(&format!("\nLogo [{}]: ", config.logo.name()))? else { return Ok(None) };
        let choice = match answer.as_str() {
            "" => return Ok(Some(config.logo)),
            "?" => {
                print!("{}", distros::columns(&distros::all().collect::<Vec<_>>(), sys::columns()));
                continue;
            }
            name => match (Choice::parse(name), distros::search(name)) {
                (Some(found), _) => found,
                (None, similar) if similar.is_empty() => {
                    println!("There is no logo '{name}'.");
                    continue;
                }
                (None, similar) => {
                    print!("{}", distros::columns(&similar, sys::columns()));
                    continue;
                }
            },
        };
        show(&logo::load(choice.distro(), config.colors), d, None);
        let Some(answer) = ask(&format!("\nUse {}? [Y/n]: ", choice.name()))? else { return Ok(None) };
        if matches!(answer.to_lowercase().as_str(), "" | "y" | "yes") {
            return Ok(Some(choice));
        }
    }
}

/// Prints the logo, if the window is wide enough for it.
fn show(art: &Logo, d: Depth, flag: Option<&Flag>) {
    if d != Depth::None && sys::columns().is_none_or(|c| art.width <= c) {
        println!();
        for line in art.paint(d, flag.map(Flag::colors).as_deref()) {
            println!("{line}");
        }
    }
}

fn cancelled() -> io::Result<()> {
    println!("\nNothing saved.");
    Ok(())
}

/// The trimmed answer, or None at the end of input.
fn ask(question: &str) -> io::Result<Option<String>> {
    print!("{question}");
    io::stdout().flush()?;
    let mut line = String::new();
    Ok((io::stdin().read_line(&mut line)? > 0).then(|| line.trim().to_string()))
}

/// A number from the list or a name; nothing means 0. None if there is no such flag.
fn choose(answer: &str) -> Option<Option<&'static Flag>> {
    match answer {
        "" | "0" | "none" => Some(None),
        _ => match answer.parse::<usize>() {
            Ok(n) => FLAGS.get(n.checked_sub(1)?).map(Some),
            Err(_) => flags::find(answer).map(Some),
        },
    }
}

fn save(path: &PathBuf, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, text)
}

/// The config text with the line for `key` changed, or added at the end.
fn set(text: &str, key: &str, value: &str) -> String {
    let is_key = |l: &str| l.split_once('=').is_some_and(|(k, _)| k.trim() == key);
    let mut out = String::new();
    let mut done = false;
    for line in text.lines() {
        if !is_key(line) {
            out += line;
        } else if !done {
            out += &format!("{key} = {value}");
            done = true;
        } else {
            continue;
        }
        out.push('\n');
    }
    if !done {
        out += &format!("{key} = {value}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_line_changes() {
        assert_eq!(set("# flag = x\nc1 = #ffffff", "flag", "gay"), "# flag = x\nc1 = #ffffff\nflag = gay\n");
        assert_eq!(set("flag=a\n# hi\nflag = b\n", "flag", "none"), "flag = none\n# hi\n");
    }

    #[test]
    fn answers() {
        let name = |a| choose(a).map(|f| f.map(|f| f.name));
        assert_eq!(name(""), Some(None));
        assert_eq!(name("0"), Some(None));
        assert_eq!(name("1"), Some(Some("rainbow")));
        assert_eq!(name("enby"), Some(Some("nonbinary")));
        assert_eq!(name("99"), None);
        assert_eq!(name("nope"), None);
    }
}
