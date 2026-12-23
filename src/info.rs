//! Collects facts about the machine from /proc, /sys and the package database.
//! Everything is optional: what can't be read is simply not shown.
use crate::sys;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const PACMAN_DB: &str = "/var/lib/pacman/local";

pub struct Usage {
    pub used: u64,
    pub total: u64,
}

pub fn read(path: impl AsRef<Path>) -> Option<String> {
    let s = String::from_utf8_lossy(&fs::read(path).ok()?).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn entries(dir: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    v
}

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn user() -> String {
    env::var("USER").or_else(|_| env::var("LOGNAME")).unwrap_or_else(|_| "user".into())
}

pub fn host() -> String {
    read("/proc/sys/kernel/hostname").unwrap_or_else(|| "localhost".into())
}

pub fn os() -> String {
    let text = read("/etc/os-release").or_else(|| read("/usr/lib/os-release")).unwrap_or_default();
    os_name(&text).unwrap_or_else(|| "Linux".into())
}

/// What the system calls itself and then what it is based on: ["linuxmint", "ubuntu", "debian"].
pub fn os_ids() -> Vec<String> {
    let text = read("/etc/os-release").or_else(|| read("/usr/lib/os-release")).unwrap_or_default();
    ids(&text)
}

fn ids(text: &str) -> Vec<String> {
    let field = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).unwrap_or("").trim_matches(['"', '\'']);
    [field("ID="), field("ID_LIKE=")].iter().flat_map(|v| v.split_whitespace()).map(String::from).collect()
}

fn os_name(text: &str) -> Option<String> {
    let line = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))?;
    Some(line.trim_matches(['"', '\'']).to_string())
}

pub fn uptime() -> Option<String> {
    let secs: f64 = read("/proc/uptime")?.split(' ').next()?.parse().ok()?;
    Some(duration(secs as u64))
}

fn duration(secs: u64) -> String {
    let (d, h, m) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

pub fn kernel() -> Option<String> {
    read("/proc/sys/kernel/osrelease")
}

/// Installed packages, and how many of those lpk's core built from source.
pub fn packages() -> Option<(usize, usize)> {
    let (mut all, mut source) = (0, 0);
    for p in entries(PACMAN_DB) {
        let Ok(desc) = fs::read(p.join("desc")) else { continue };
        all += 1;
        let mark = b"%PACKAGER%\nmklfs\n";
        source += desc.windows(mark.len()).any(|w| w == mark) as usize;
    }
    (all > 0).then_some((all, source))
}

/// Version of an installed package, without the package release: "5.3".
fn package_version(name: &str) -> Option<String> {
    fs::read_dir(PACMAN_DB).ok()?.flatten().find_map(|e| {
        let dir = e.file_name().into_string().ok()?;
        let mut parts = dir.rsplitn(3, '-');
        let (_, version, pkg) = (parts.next()?, parts.next()?, parts.next()?);
        (pkg == name).then(|| version.rsplit(':').next().unwrap_or(version).to_string())
    })
}

fn with_version(label: &str, package: &str) -> String {
    match package_version(package) {
        Some(v) => format!("{label} {v}"),
        None => label.to_string(),
    }
}

const SHELLS: [&str; 9] = ["bash", "zsh", "fish", "nu", "oxsh", "dash", "ksh", "sh", "tcsh"];

/// Names of the processes above us, nearest first.
fn ancestors() -> Vec<String> {
    let mut names = vec![];
    let mut pid = std::os::unix::process::parent_id();
    while pid > 1 && names.len() < 32 {
        // "pid (comm) state ppid ...": comm may itself contain spaces and brackets.
        let Some(stat) = read(format!("/proc/{pid}/stat")) else { break };
        let (Some(a), Some(b)) = (stat.find('('), stat.rfind(')')) else { break };
        names.push(stat[a + 1..b].trim_start_matches('-').to_string());
        pid = stat[b + 1..].split_whitespace().nth(1).and_then(|p| p.parse().ok()).unwrap_or(0);
    }
    names
}

/// (shell, terminal)
pub fn session() -> (Option<String>, Option<String>) {
    let up = ancestors();
    let shell = up
        .iter()
        .find(|n| SHELLS.contains(&n.as_str()))
        .cloned()
        .or_else(|| Some(file_name(Path::new(&env::var("SHELL").ok()?))))
        .map(|s| with_version(&s, &s));
    const TERMINALS: [&str; 14] = [
        "xfce4-terminal", "ghostty", "kitty", "alacritty", "foot", "konsole", "wezterm-gui", "xterm",
        "gnome-terminal-", "ptyxis-agent", "tilix", "st", "urxvt", "code",
    ];
    let terminal = up
        .iter()
        .find(|n| TERMINALS.contains(&n.as_str()))
        .map(|n| n.trim_end_matches("-gui").trim_end_matches("-agent").trim_end_matches('-').to_string())
        .map(|t| with_version(&t, &t))
        .or_else(|| env::var("TERM_PROGRAM").ok().filter(|t| !t.is_empty()))
        .or_else(|| env::var("SSH_TTY").ok().map(|_| "ssh".into()))
        .or_else(|| (env::var("TERM").ok()? == "linux").then(|| "console".into()));
    (shell, terminal)
}

pub fn desktop() -> Option<String> {
    let raw = env::var("XDG_CURRENT_DESKTOP").ok().filter(|d| !d.is_empty())?;
    let name = raw.split(':').next_back()?;
    let mut out = match name {
        "XFCE" => with_version("Xfce", "xfce4-session"),
        "KDE" => with_version("Plasma", "plasma-desktop"),
        "GNOME" => with_version("GNOME", "gnome-shell"),
        other => other.to_string(),
    };
    match env::var("XDG_SESSION_TYPE").as_deref() {
        Ok("x11") => out += " · X11",
        Ok("wayland") => out += " · Wayland",
        _ => {}
    }
    Some(out)
}

pub fn board() -> Option<String> {
    let dmi = |f: &str| {
        read(format!("/sys/class/dmi/id/{f}"))
            .filter(|s| !["Default string", "To Be Filled By O.E.M.", "System Product Name"].contains(&s.as_str()))
    };
    dmi("product_name").or_else(|| dmi("board_name"))
}

/// Temperature in °C from the first sensor chip with one of these names.
fn temperature(hwmon: impl AsRef<Path>, chips: &[&str]) -> Option<u32> {
    let chip = entries(hwmon)
        .into_iter()
        .find(|h| read(h.join("name")).is_some_and(|n| chips.contains(&n.as_str())))?;
    let milli: u32 = read(chip.join("temp1_input"))?.parse().ok()?;
    Some((milli + 500) / 1000)
}

pub fn cpu() -> Option<(String, Option<u32>)> {
    let text = read("/proc/cpuinfo")?;
    let field = |key: &str| {
        text.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim())
    };
    let threads = text.lines().filter(|l| l.starts_with("processor")).count();
    let mut out = cpu_name(field("model name")?);
    match field("cpu cores").and_then(|c| c.parse::<usize>().ok()) {
        Some(cores) if cores < threads => out += &format!(" · {cores}c/{threads}t"),
        _ => out += &format!(" · {threads} cores"),
    }
    Some((out, temperature("/sys/class/hwmon", &["k10temp", "zenpower", "coretemp"])))
}

/// "AMD Ryzen 7 5800X 8-Core Processor" -> "Ryzen 7 5800X"
fn cpu_name(model: &str) -> String {
    model
        .replace("(R)", "")
        .replace("(TM)", "")
        .split(" @ ")
        .next()
        .unwrap_or_default()
        .split(" with ")
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .filter(|w| !["AMD", "Intel", "CPU", "Processor"].contains(w) && !w.ends_with("-Core"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub struct Gpu {
    pub name: String,
    pub temp: Option<u32>,
    pub vram: Option<Usage>,
}

/// The graphics card with the most memory, so a real card wins over a built-in one.
pub fn gpu() -> Option<Gpu> {
    let number = |p: PathBuf| read(p)?.parse::<u64>().ok();
    let dev = cards().into_iter().map(|c| c.join("device")).filter(|d| d.join("vendor").exists()).max_by_key(|d| {
        number(d.join("mem_info_vram_total")).unwrap_or(0)
    })?;
    let hex = |f: &str| Some(read(dev.join(f))?.trim_start_matches("0x").to_lowercase());
    let (vendor, device) = (hex("vendor")?, hex("device")?);
    let revision = hex("revision").unwrap_or_default();

    let name = read("/usr/share/libdrm/amdgpu.ids")
        .filter(|_| vendor == "1002")
        .and_then(|t| amd_name(&t, &device, &revision))
        .or_else(|| pci_name(&read("/usr/share/hwdata/pci.ids").or_else(|| read("/usr/share/misc/pci.ids"))?, &vendor, &device))
        .unwrap_or_else(|| format!("{vendor}:{device}"));
    Some(Gpu {
        name: name.trim_start_matches("AMD ").to_string(),
        temp: temperature(dev.join("hwmon"), &["amdgpu", "nouveau", "xe", "i915"]),
        vram: number(dev.join("mem_info_vram_total"))
            .zip(number(dev.join("mem_info_vram_used")))
            .map(|(total, used)| Usage { used, total }),
    })
}

/// /sys/class/drm/card0, card1... without their connectors (card1-DP-1).
fn cards() -> Vec<PathBuf> {
    entries("/sys/class/drm")
        .into_iter()
        .filter(|p| file_name(p).strip_prefix("card").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())))
        .collect()
}

fn amd_name(ids: &str, device: &str, revision: &str) -> Option<String> {
    ids.lines().find_map(|l| {
        let mut f = l.split(',').map(str::trim);
        let hit = f.next()?.eq_ignore_ascii_case(device) && f.next()?.eq_ignore_ascii_case(revision);
        hit.then(|| f.next().map(String::from)).flatten()
    })
}

fn pci_name(ids: &str, vendor: &str, device: &str) -> Option<String> {
    let line = ids
        .lines()
        .skip_while(|l| !l.starts_with(vendor))
        .skip(1)
        .take_while(|l| l.starts_with('\t') || l.starts_with('#'))
        .find_map(|l| l.strip_prefix('\t')?.strip_prefix(device))?
        .trim();
    // "Navi 21 [Radeon RX 6800 XT]": the bracketed part is the name people know.
    let inner = line.split_once('[').and_then(|(_, r)| r.split_once(']')).map(|(n, _)| n);
    Some(inner.unwrap_or(line).to_string())
}

pub fn display() -> Option<String> {
    let modes: Vec<_> = cards()
        .iter()
        .flat_map(|c| sys::display_modes(&format!("/dev/dri/{}", file_name(c))))
        .map(|(w, h, hz)| format!("{w}×{h} @ {hz}Hz"))
        .collect();
    let names: Vec<_> = entries("/sys/class/drm")
        .iter()
        .filter(|p| read(p.join("status")).as_deref() == Some("connected"))
        .filter_map(|p| monitor_name(&fs::read(p.join("edid")).ok()?))
        .collect();
    match (&modes[..], &names[..]) {
        ([], []) => None,
        ([], _) => Some(names.join(" + ")),
        ([mode], [name]) => Some(format!("{name} · {mode}")),
        _ => Some(modes.join(" + ")),
    }
}

/// EDID keeps the name in one of four 18-byte descriptors, tagged 0xFC.
fn monitor_name(edid: &[u8]) -> Option<String> {
    let d = (54..=108).step_by(18).filter_map(|i| edid.get(i..i + 18)).find(|d| d[..4] == [0, 0, 0, 0xFC])?;
    let s = String::from_utf8_lossy(&d[5..]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

pub fn memory() -> Option<Usage> {
    let text = read("/proc/meminfo")?;
    let kib = |key: &str| {
        text.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse::<u64>().ok())
    };
    let total = kib("MemTotal:")? * 1024;
    Some(Usage { used: total.saturating_sub(kib("MemAvailable:")? * 1024), total })
}

pub fn disk() -> Option<Usage> {
    sys::disk("/").map(|(used, total)| Usage { used, total })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_names_are_shortened() {
        assert_eq!(cpu_name("AMD Ryzen 7 5800X 8-Core Processor"), "Ryzen 7 5800X");
        assert_eq!(cpu_name("Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz"), "Core i7-8550U");
        assert_eq!(cpu_name("AMD Ryzen 7 7840U w/ Radeon 780M Graphics"), "Ryzen 7 7840U w/ Radeon 780M Graphics");
    }

    #[test]
    fn gpu_names_are_found() {
        let amd = "73BF,\tC1,\tAMD Radeon RX 6800 XT\n73BF,\tC3,\tAMD Radeon RX 6800\n";
        assert_eq!(amd_name(amd, "73bf", "c3").unwrap(), "AMD Radeon RX 6800");
        assert_eq!(amd_name(amd, "73bf", "00"), None);
        let pci = "1002  AMD\n\t73bf  Navi 21 [Radeon RX 6800 XT]\n10de  NVIDIA\n\t2684  AD102 [GeForce RTX 4090]\n";
        assert_eq!(pci_name(pci, "10de", "2684").unwrap(), "GeForce RTX 4090");
        assert_eq!(pci_name(pci, "1002", "2684"), None);
    }

    #[test]
    fn durations() {
        assert_eq!(duration(59 * 60), "59m");
        assert_eq!(duration(3 * 3600 + 120), "3h 2m");
        assert_eq!(duration(2 * 86400 + 3600), "2d 1h");
    }

    #[test]
    fn os_name_is_unquoted() {
        assert_eq!(os_name("ID=mint\nPRETTY_NAME=\"Linux Mint 22\"").unwrap(), "Linux Mint 22");
        assert_eq!(ids("NAME=x\nID_LIKE=\"ubuntu debian\"\nID=linuxmint\n"), ["linuxmint", "ubuntu", "debian"]);
        assert!(ids("NAME=x").is_empty());
    }
}
