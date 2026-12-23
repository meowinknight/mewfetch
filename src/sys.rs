//! The few libc calls we need, declared by hand. 64-bit Linux only.
use std::collections::hash_map::RandomState;
use std::ffi::{CString, c_char, c_int, c_ulong, c_void};
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

unsafe extern "C" {
    fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
    fn statvfs(path: *const c_char, buf: *mut c_void) -> c_int;
    fn tcgetattr(fd: c_int, t: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, when: c_int, t: *const Termios) -> c_int;
    fn poll(fds: *mut PollFd, count: c_ulong, ms: c_int) -> c_int;
    fn signal(sig: c_int, handler: usize) -> usize;
}

/// A random number below `end`. The hasher's keys come from the kernel.
pub fn random(end: usize) -> usize {
    (RandomState::new().build_hasher().finish() % end.max(1) as u64) as usize
}

/// Width of the terminal on stdout, if it is one.
pub fn columns() -> Option<usize> {
    size().map(|(columns, _)| columns)
}

/// (columns, rows) of the terminal on stdout.
pub fn size() -> Option<(usize, usize)> {
    let mut ws = [0u16; 4];
    let ok = unsafe { ioctl(1, 0x5413, ws.as_mut_ptr()) } == 0;
    (ok && ws[1] > 0).then_some((ws[1] as usize, ws[0] as usize))
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Termios {
    input: u32,
    output: u32,
    control: u32,
    local: u32,
    line: u8,
    chars: [u8; 32],
    speed: [u32; 2],
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

static STOPPED: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_: c_int) {
    STOPPED.store(true, Ordering::Relaxed);
}

/// Notices key presses on stdin without reading them, so the shell still gets what was typed.
/// Ctrl-C and the like count as a key too. The terminal is put back on drop.
pub struct Keys {
    old: Termios,
    handlers: [(c_int, usize); 4],
}

impl Keys {
    pub fn watch() -> Option<Keys> {
        const ICANON: u32 = 0o2;
        const ECHO: u32 = 0o10;
        const VTIME: usize = 5;
        const VMIN: usize = 6;
        const SIG_IGN: usize = 1;
        let mut old = Termios::default();
        if unsafe { tcgetattr(0, &mut old) } != 0 {
            return None;
        }
        // Hangup, interrupt, terminate; and no stopping (Ctrl-Z) with the terminal in this state.
        let handler = stop as extern "C" fn(c_int) as usize;
        let handlers = [(1, handler), (2, handler), (15, handler), (20, SIG_IGN)]
            .map(|(sig, new)| (sig, unsafe { signal(sig, new) }));
        let mut new = old;
        new.local &= !(ICANON | ECHO);
        new.chars[VTIME] = 0;
        new.chars[VMIN] = 1;
        let keys = Keys { old, handlers };
        (unsafe { tcsetattr(0, 0, &new) } == 0).then_some(keys)
    }

    /// Waits this long for a key.
    pub fn pressed(&self, wait: Duration) -> bool {
        const POLLIN: i16 = 1;
        let mut fd = PollFd { fd: 0, events: POLLIN, revents: 0 };
        let ready = unsafe { poll(&mut fd, 1, wait.as_millis() as c_int) } > 0;
        ready || STOPPED.load(Ordering::Relaxed)
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        unsafe { tcsetattr(0, 0, &self.old) };
        for (sig, old) in self.handlers {
            unsafe { signal(sig, old) };
        }
    }
}

/// (used, total) bytes of the filesystem holding `path`.
pub fn disk(path: &str) -> Option<(u64, u64)> {
    let path = CString::new(path).ok()?;
    let mut b = [0u64; 32]; // bigger than struct statvfs; it starts with u64 fields
    if unsafe { statvfs(path.as_ptr(), b.as_mut_ptr().cast()) } != 0 {
        return None;
    }
    let (frsize, blocks, free) = (b[1], b[2], b[3]);
    (blocks > 0).then(|| (blocks.saturating_sub(free) * frsize, blocks * frsize))
}

#[repr(C)]
#[derive(Default)]
struct CardRes {
    fb_ptr: u64,
    crtc_ptr: u64,
    connector_ptr: u64,
    encoder_ptr: u64,
    fbs: u32,
    crtcs: u32,
    connectors: u32,
    encoders: u32,
    limits: [u32; 4],
}

#[repr(C)]
#[derive(Default)]
struct Crtc {
    connectors_ptr: u64,
    connectors: u32,
    id: u32,
    fb: u32,
    x: u32,
    y: u32,
    gamma: u32,
    valid: u32,
    clock: u32,
    h: [u16; 5], // display, sync start, sync end, total, skew
    v: [u16; 5], // display, sync start, sync end, total, scan
    vrefresh: u32,
    flags: u32,
    kind: u32,
    name: [u8; 32],
}

/// Active display modes of a DRM card as (width, height, Hz).
pub fn display_modes(card: &str) -> Vec<(u16, u16, u32)> {
    const GET_RESOURCES: c_ulong = 0xC040_64A0;
    const GET_CRTC: c_ulong = 0xC068_64A1;
    let Ok(f) = File::open(card) else { return vec![] };
    let fd = f.as_raw_fd();

    // The first call only asks how many there are.
    let mut res = CardRes::default();
    if unsafe { ioctl(fd, GET_RESOURCES, &mut res) } != 0 {
        return vec![];
    }
    let mut ids = vec![0u32; res.crtcs as usize];
    let mut res = CardRes { crtc_ptr: ids.as_mut_ptr() as u64, crtcs: res.crtcs, ..Default::default() };
    if unsafe { ioctl(fd, GET_RESOURCES, &mut res) } != 0 {
        return vec![];
    }
    ids.into_iter()
        .filter_map(|id| {
            let mut c = Crtc { id, ..Default::default() };
            let ok = unsafe { ioctl(fd, GET_CRTC, &mut c) } == 0;
            let pixels = c.h[3] as f64 * c.v[3] as f64;
            (ok && c.valid != 0 && pixels > 0.0)
                .then(|| (c.h[0], c.v[0], (c.clock as f64 * 1000.0 / pixels).round() as u32))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structs_match_the_kernel() {
        assert_eq!(size_of::<CardRes>(), 0x40);
        assert_eq!(size_of::<Crtc>(), 0x68);
        assert_eq!(size_of::<Termios>(), 60);
    }
}
