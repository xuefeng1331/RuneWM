//! The consoles, and a look at what the monitor shows. Nothing here ever draws anything.

use std::{
    fs::File,
    io::{self, Read, Seek},
    os::fd::{AsFd, AsRawFd, BorrowedFd},
    path::Path,
    time::{Duration, Instant},
};

use smithay::reexports::drm::{self, control::{Device as _, Mode, crtc}};

const VT_OPENQRY: u64 = 0x5600;
const VT_SETMODE: u64 = 0x5602;
const VT_RELDISP: u64 = 0x5605;
const VT_ACTIVATE: u64 = 0x5606;
const KDSETMODE: u64 = 0x4B3A;
const TIOCVHANGUP: u64 = 0x5437;
const TEXT: i32 = 0;
const GRAPHICS: i32 = 1;

/// Whoever keeps this open keeps the console: logind starts a text login on every one that nobody has open.
pub fn tty(vt: i32) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    File::options().read(true).write(true).custom_flags(libc::O_NOCTTY | libc::O_CLOEXEC).open(format!("/dev/tty{vt}"))
}

/// The same for somebody new: what others have left open there is cut off, so it can't listen or type.
pub fn fresh(vt: i32) -> io::Result<File> {
    ioctl(&tty(vt)?, TIOCVHANGUP, 0)?;
    tty(vt)
}

fn ioctl(file: &File, what: u64, value: i32) -> io::Result<()> {
    // SAFETY: these take a plain number
    if unsafe { libc::ioctl(file.as_raw_fd(), what as _, value as libc::c_long) } < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// A console nobody uses.
pub fn free_vt() -> io::Result<i32> {
    let mut found: i32 = -1;
    // SAFETY: it writes one number
    if unsafe { libc::ioctl(tty(0)?.as_raw_fd(), VT_OPENQRY as _, &mut found) } < 0 {
        return Err(io::Error::last_os_error());
    }
    if found > 0 { Ok(found) } else { Err(io::Error::other("all consoles are in use")) }
}

/// `struct vt_mode` of the kernel.
#[repr(C)]
struct VtMode {
    mode: u8,
    waitv: u8,
    relsig: i16,
    acqsig: i16,
    frsig: i16,
}

fn set_mode(file: &File, mode: u8, relsig: i32) -> io::Result<()> {
    let mode = VtMode { mode, waitv: 0, relsig: relsig as i16, acqsig: 0, frsig: 0 };
    // SAFETY: it reads one of these
    if unsafe { libc::ioctl(file.as_raw_fd(), VT_SETMODE as _, &mode) } < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// From now on the kernel writes no text on this console, so it doesn't touch what the monitor shows either.
/// Nobody could leave such a console anymore, not even with Ctrl+Alt+F1, so the kernel asks us before it goes to another one.
/// If we aren't there anymore, it makes a text console of it by itself. A desktop takes all this over from us.
pub fn no_text(vt: i32) -> io::Result<()> {
    let tty = tty(vt)?;
    set_mode(&tty, 1, libc::SIGUSR1)?;
    ioctl(&tty, KDSETMODE, GRAPHICS)
}

/// The kernel asks whether it may leave one of these consoles. Always.
pub extern "C" fn may_leave(_: libc::c_int) {
    // SAFETY: only plain system calls, and errno is as it was afterwards
    unsafe {
        let before = *libc::__errno_location();
        let front = libc::open(c"/dev/tty0".as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        if front >= 0 {
            libc::ioctl(front, VT_RELDISP as _, 1 as libc::c_long);
            libc::close(front);
        }
        *libc::__errno_location() = before;
    }
}

/// The way back, for the day everything else has failed.
pub fn text(vt: i32) {
    if let Ok(tty) = tty(vt) {
        let _ = (ioctl(&tty, KDSETMODE, TEXT), set_mode(&tty, 0, 0));
    }
}

pub fn switch_to(vt: i32) -> io::Result<()> {
    ioctl(&tty(0)?, VT_ACTIVATE, vt)
}

/// Which console is in front. The file tells when that changes.
pub struct Front(File);

impl Front {
    pub fn new() -> io::Result<Self> {
        Ok(Self(File::open("/sys/class/tty/tty0/active")?))
    }

    pub fn vt(&mut self) -> i32 {
        let mut text = String::new();
        let _ = self.0.rewind();
        let _ = self.0.read_to_string(&mut text);
        text.trim().strip_prefix("tty").and_then(|n| n.parse().ok()).unwrap_or(0)
    }

    /// Waits until this one is in front. The one before may need a moment to let go.
    pub fn wait_for(&mut self, vt: i32, most: Duration) -> bool {
        let end = Instant::now() + most;
        while self.vt() != vt {
            if Instant::now() > end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }
}

impl AsRawFd for Front {
    fn as_raw_fd(&self) -> i32 {
        self.0.as_raw_fd()
    }
}

struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl drm::control::Device for Card {}

/// All graphics cards, only to look at them.
pub struct Cards(Vec<Card>);

/// One picture that is on a monitor: its card, the part of the card that shows it, and its number.
pub type Shown = (usize, u32, u32);

impl Cards {
    /// Only while somebody draws on them: the first one to open a card would own it, and nobody else could draw then.
    pub fn look() -> Self {
        let mut all = Vec::new();
        for file in std::fs::read_dir("/dev/dri").into_iter().flatten().flatten() {
            if !file.file_name().to_string_lossy().starts_with("card") {
                continue;
            }
            if let Ok(card) = File::options().read(true).write(true).open(file.path()).map(Card) {
                // just in case nobody did
                let _ = drm::Device::release_master_lock(&card);
                all.push(card);
            }
        }
        Self(all)
    }

    fn each(&self) -> impl Iterator<Item = (usize, crtc::Info)> {
        self.0.iter().enumerate().flat_map(|(i, card)| {
            let parts = card.resource_handles().map(|r| r.crtcs().to_vec()).unwrap_or_default();
            parts.into_iter().filter_map(move |c| card.get_crtc(c).ok()).map(move |c| (i, c))
        })
    }

    /// Everything that is on a monitor right now.
    pub fn shown(&self) -> Vec<Shown> {
        self.each().filter_map(|(i, c)| Some((i, u32::from(c.handle()), u32::from(c.framebuffer()?)))).collect()
    }

    /// How big and how fast the picture of this one is.
    pub fn mode(&self, part: u32) -> Option<Mode> {
        self.each().find(|(_, c)| u32::from(c.handle()) == part).and_then(|(_, c)| c.mode())
    }

    /// Lets go of the others, which may want to sleep.
    pub fn only(mut self, card: usize) -> Self {
        Self(vec![self.0.swap_remove(card)])
    }
}

/// As the settings of RuneWM write it.
pub fn lines(mode: &Mode) -> String {
    let ((w, h), (_, _, wide), (_, _, high)) = (mode.size(), mode.hsync(), mode.vsync());
    let dots = (wide as f64 * high as f64).max(1.0);
    let hz = if mode.clock() == 0 { mode.vrefresh() as f64 } else { mode.clock() as f64 * 1000.0 / dots };
    format!("resolution = {w}x{h}\nrefresh = {hz:.2}\n")
}

/// Waits for the driver of the graphics card, which on some computers comes late.
pub fn wait_for_card(most: Duration) {
    let end = Instant::now() + most;
    let there = || Path::new("/dev/dri").read_dir().into_iter().flatten().flatten().any(|f| f.file_name().to_string_lossy().starts_with("card"));
    while !there() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
}
