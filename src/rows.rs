//! Which rows of text are shown: groups of names, with an empty line between groups.
pub type Rows = Vec<Vec<&'static str>>;

const NAMES: [&str; 14] = [
    "kernel", "packages", "desktop", "terminal", "shell", "pride", "board", "cpu", "gpu", "display", "memory", "vram", "disk",
    "palette",
];
const ALL: &str = "kernel, packages, desktop, terminal, shell, pride / board, cpu, gpu, display / memory, vram, disk / palette";

/// "kernel, cpu / memory", or "all". None if a name is unknown or there are none.
pub fn parse(text: &str) -> Option<Rows> {
    let text = if text.trim() == "all" { ALL } else { text };
    let mut rows = Rows::new();
    for group in text.split('/') {
        let names = group.split([',', ' ']).filter(|n| !n.is_empty());
        let names: Vec<_> = names.map(|n| NAMES.into_iter().find(|k| *k == n)).collect::<Option<_>>()?;
        if !names.is_empty() {
            rows.push(names);
        }
    }
    (!rows.is_empty()).then_some(rows)
}

pub fn all() -> Rows {
    parse(ALL).unwrap_or_default()
}

/// As written in the config file.
pub fn write(rows: &Rows) -> String {
    rows.iter().map(|g| g.join(", ")).collect::<Vec<_>>().join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_read_and_written() {
        assert_eq!(parse("cpu,gpu /  / memory"), Some(vec![vec!["cpu", "gpu"], vec!["memory"]]));
        assert_eq!(parse("cpu, wifi"), None);
        assert_eq!(parse(" / "), None);
        assert_eq!(write(&all()), ALL);
        assert_eq!(all().concat(), NAMES);
    }
}
