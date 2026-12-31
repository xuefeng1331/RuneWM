//! Asks PAM, the part of Linux that knows the passwords, whether somebody may come in.
//!
//! It all goes through lines of text, so that the asking can live in a program of its own: a broken PAM module takes nobody's desktop down.
//! PAM says `ask secret Password:`, `ask plain Name:`, `tell ...` or `warn ...`, and every `ask` waits for one line. In the end there is `ok` or `no`.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    io::{BufRead, Write},
    path::Path,
    ptr,
};

#[repr(C)]
struct Message {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Answer {
    text: *mut c_char,
    code: c_int,
}

type Ask = extern "C" fn(c_int, *mut *const Message, *mut *mut Answer, *mut c_void) -> c_int;

#[repr(C)]
struct Conversation {
    ask: Ask,
    with: *mut c_void,
}

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, talk: *const Conversation, out: *mut *mut c_void) -> c_int;
    fn pam_end(pam: *mut c_void, status: c_int) -> c_int;
    fn pam_authenticate(pam: *mut c_void, flags: c_int) -> c_int;
    fn pam_setcred(pam: *mut c_void, flags: c_int) -> c_int;
    fn pam_strerror(pam: *mut c_void, status: c_int) -> *const c_char;
    fn pam_acct_mgmt(pam: *mut c_void, flags: c_int) -> c_int;
    fn pam_chauthtok(pam: *mut c_void, flags: c_int) -> c_int;
    fn pam_open_session(pam: *mut c_void, flags: c_int) -> c_int;
    fn pam_close_session(pam: *mut c_void, flags: c_int) -> c_int;
    fn pam_putenv(pam: *mut c_void, line: *const c_char) -> c_int;
    fn pam_getenvlist(pam: *mut c_void) -> *mut *mut c_char;
    fn pam_set_item(pam: *mut c_void, kind: c_int, item: *const c_void) -> c_int;
    fn pam_get_item(pam: *mut c_void, kind: c_int, item: *mut *const c_void) -> c_int;
}

const SUCCESS: c_int = 0;
const BUFFER: c_int = 5;
const TALK: c_int = 19;
const REFRESH: c_int = 0x10;
const ESTABLISH: c_int = 0x2;
const DELETE: c_int = 0x4;
/// the password is right, but too old
const TOO_OLD: c_int = 12;
const ONLY_IF_OLD: c_int = 0x20;
const USER: c_int = 2;
const TTY: c_int = 3;
/// PAM never asks more than this at once
const MOST: c_int = 32;

/// The other end of the conversation.
pub struct Talk {
    pub hears: Box<dyn BufRead>,
    pub says: Box<dyn Write>,
}

impl Talk {
    pub fn say(&mut self, word: &str, text: &str) -> bool {
        // one line is one message, and nobody reads a novel before logging in
        let text: String = text.trim().chars().take(1000).map(|c| if c.is_control() { ' ' } else { c }).collect();
        writeln!(self.says, "{word} {text}").and_then(|()| self.says.flush()).is_ok()
    }

    fn hear(&mut self) -> Option<Vec<u8>> {
        // big enough not to move, or there would be copies of a password
        let mut line = Vec::with_capacity(4200);
        self.hears.read_until(b'\n', &mut line).ok()?;
        // without its end it was cut off, and half a password is no answer
        (line.pop()? == b'\n').then_some(line)
    }
}

/// Nothing of a password stays in memory.
pub fn wipe(secret: &mut [u8]) {
    for byte in secret {
        // SAFETY: a plain write to a byte we have; volatile, or it would be left out as useless
        unsafe { ptr::write_volatile(byte, 0) };
    }
}

extern "C" fn converse(count: c_int, messages: *mut *const Message, out: *mut *mut Answer, with: *mut c_void) -> c_int {
    if !(1..=MOST).contains(&count) || messages.is_null() || out.is_null() || with.is_null() {
        return TALK;
    }
    // SAFETY: PAM hands back what was given to pam_start, and that lives as long as the Pam it belongs to
    let talk = unsafe { &mut *with.cast::<Talk>() };
    // SAFETY: PAM frees these itself with free()
    let answers = unsafe { libc::calloc(count as usize, size_of::<Answer>()) }.cast::<Answer>();
    if answers.is_null() {
        return BUFFER;
    }
    let mut fine = true;
    for i in 0..count as usize {
        // SAFETY: there are `count` of both
        let (message, answer) = unsafe { (&**messages.add(i), &mut *answers.add(i)) };
        let text = if message.text.is_null() { "".into() } else {
            // SAFETY: a string that ends, from PAM
            unsafe { CStr::from_ptr(message.text) }.to_string_lossy()
        };
        fine = match message.style {
            1 | 2 => talk.say(if message.style == 1 { "ask secret" } else { "ask plain" }, &text) && match talk.hear() {
                Some(mut line) => {
                    line.push(0);
                    // SAFETY: it ends with a zero; a copy that PAM may free
                    answer.text = unsafe { libc::strdup(line.as_ptr().cast()) };
                    wipe(&mut line);
                    !answer.text.is_null()
                }
                None => false,
            },
            3 => talk.say("warn", &text),
            _ => talk.say("tell", &text),
        };
        if !fine {
            break;
        }
    }
    if fine {
        // SAFETY: checked above
        unsafe { *out = answers };
        return SUCCESS;
    }
    for i in 0..count as usize {
        // SAFETY: from calloc, so what wasn't answered is null, and free() takes that
        unsafe {
            let text = (*answers.add(i)).text;
            if !text.is_null() {
                wipe(std::slice::from_raw_parts_mut(text.cast(), libc::strlen(text)));
            }
            libc::free(text.cast());
        }
    }
    // SAFETY: ours
    unsafe { libc::free(answers.cast()) };
    TALK
}

pub struct Pam {
    handle: *mut c_void,
    last: c_int,
    /// what the C side points at
    pub talk: Box<Talk>,
}

impl Pam {
    pub fn new(service: &str, user: &str, talk: Talk) -> Result<Self, String> {
        let mut talk = Box::new(talk);
        let (service, user) = (CString::new(service).map_err(|e| e.to_string())?, CString::new(user).map_err(|e| e.to_string())?);
        // without a name, PAM asks for it
        let user = if user.is_empty() { ptr::null() } else { user.as_ptr() };
        let with = Conversation { ask: converse, with: (&raw mut *talk).cast() };
        let mut handle = ptr::null_mut();
        // SAFETY: all of it lives through the call; PAM copies the strings and the struct
        let last = unsafe { pam_start(service.as_ptr(), user, &with, &mut handle) };
        if last != SUCCESS || handle.is_null() {
            return Err("PAM doesn't start".into());
        }
        Ok(Self { handle, last, talk })
    }

    pub fn result(&mut self, status: c_int) -> Result<(), String> {
        self.last = status;
        if status == SUCCESS {
            return Ok(());
        }
        // SAFETY: always a string that ends
        Err(unsafe { CStr::from_ptr(pam_strerror(self.handle, status)) }.to_string_lossy().into_owned())
    }

    pub fn authenticate(&mut self) -> Result<(), String> {
        // SAFETY: a handle that pam_start gave us
        let status = unsafe { pam_authenticate(self.handle, 0) };
        self.result(status)
    }

    /// Whether they may come in at this hour, and with a password this old. An old one is changed on the spot.
    pub fn may_enter(&mut self) -> Result<(), String> {
        // SAFETY: as above
        let status = unsafe { pam_acct_mgmt(self.handle, 0) };
        if status != TOO_OLD {
            return self.result(status);
        }
        let status = unsafe { pam_chauthtok(self.handle, ONLY_IF_OLD) };
        self.result(status)
    }

    /// The name of the one who came in, which isn't always the one that was typed.
    pub fn user(&mut self) -> Option<String> {
        let mut name = ptr::null();
        // SAFETY: PAM keeps the string, and it is copied right away
        unsafe {
            let status = pam_get_item(self.handle, USER, &mut name);
            (status == SUCCESS && !name.is_null()).then(|| CStr::from_ptr(name.cast()).to_string_lossy().into_owned())
        }
    }

    pub fn tty(&mut self, name: &str) {
        if let Ok(name) = CString::new(name) {
            // SAFETY: PAM copies it
            unsafe { pam_set_item(self.handle, TTY, name.as_ptr().cast()) };
        }
    }

    /// Something for the environment, which also tells pam_systemd what kind of session this is.
    pub fn set(&mut self, name: &str, value: &str) {
        if let Ok(line) = CString::new(format!("{name}={value}")) {
            // SAFETY: PAM copies it
            unsafe { pam_putenv(self.handle, line.as_ptr()) };
        }
    }

    /// Everything PAM's modules want programs to know.
    pub fn environment(&mut self) -> Vec<(String, String)> {
        let mut all = Vec::new();
        // SAFETY: a list that ends with null, and it is ours to free
        unsafe {
            let list = pam_getenvlist(self.handle);
            let mut at = list;
            while !at.is_null() && !(*at).is_null() {
                if let Some((name, value)) = CStr::from_ptr(*at).to_string_lossy().split_once('=') {
                    all.push((name.to_string(), value.to_string()));
                }
                libc::free((*at).cast());
                at = at.add(1);
            }
            libc::free(list.cast());
        }
        all
    }

    pub fn open(&mut self) -> Result<(), String> {
        // SAFETY: a handle that pam_start gave us
        let status = unsafe { pam_setcred(self.handle, ESTABLISH) };
        self.result(status)?;
        let status = unsafe { pam_open_session(self.handle, 0) };
        self.result(status)
    }

    pub fn close(&mut self) {
        // SAFETY: as above
        unsafe {
            pam_close_session(self.handle, 0);
            self.last = pam_setcred(self.handle, DELETE);
        }
    }
}

impl Drop for Pam {
    fn drop(&mut self) {
        // SAFETY: only once, and nobody uses it afterwards
        unsafe { pam_end(self.handle, self.last) };
    }
}

/// The rules PAM should follow for the lock screen: our own if they are installed, or else those of other programs that ask for the same thing.
pub fn rules() -> Option<&'static str> {
    ["runewm", "hyprlock", "swaylock", "login", "system-auth"].into_iter()
        .find(|name| ["/etc/pam.d", "/usr/lib/pam.d"].iter().any(|dir| Path::new(dir).join(name).is_file()))
}

/// Whether this service knows ways without a password, such as a finger or a key that is plugged in. Somebody has to ask for those first.
pub fn without_typing(service: &str) -> bool {
    finger_in(&["/etc/pam.d".as_ref(), "/usr/lib/pam.d".as_ref()], service)
}

fn finger_in(dirs: &[&Path], service: &str) -> bool {
    fn look(dirs: &[&Path], name: &str, deep: u8) -> bool {
        let Some(text) = dirs.iter().find_map(|dir| std::fs::read_to_string(dir.join(name)).ok()) else { return false };
        text.lines().any(|line| {
            let mut words = line.split_whitespace();
            match words.next().map(|w| w.trim_start_matches('-')) {
                Some("auth") => match (words.next(), words.next()) {
                    (Some("include" | "substack"), Some(other)) => deep > 0 && look(dirs, other, deep - 1),
                    _ => ["fprint", "u2f", "howdy", "fingwit", "pkcs11"].iter().any(|m| line.contains(m)),
                },
                Some("@include") => words.next().is_some_and(|other| deep > 0 && look(dirs, other, deep - 1)),
                _ => false,
            }
        })
    }
    look(dirs, service, 4)
}

/// Whose session this is.
pub fn me() -> Option<String> {
    // SAFETY: only a number
    name_of(unsafe { libc::getuid() })
}

/// The one with this number, if there is such an account.
pub fn name_of(uid: u32) -> Option<String> {
    let mut room = vec![0; 16 * 1024];
    // SAFETY: zeros are a valid entry; it only points into `room`, which is still there when the name is read
    unsafe {
        let (mut entry, mut found) = (std::mem::zeroed::<libc::passwd>(), std::ptr::null_mut());
        libc::getpwuid_r(uid, &mut entry, room.as_mut_ptr(), room.len(), &mut found);
        (!found.is_null()).then(|| CStr::from_ptr(entry.pw_name).to_string_lossy().into_owned())
    }
}

/// `runewm --ask-pam`: what the lock screen starts. It only ever asks about the one who started it.
pub fn helper() -> i32 {
    let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: a password mustn't end up in a file when this crashes
    unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) };
    let mut talk = Talk { hears: Box::new(std::io::stdin().lock()), says: Box::new(std::io::stdout()) };
    let (Some(rules), Some(me)) = (rules(), me()) else {
        talk.say("no", "PAM isn't set up");
        return 1;
    };
    let mut pam = match Pam::new(rules, &me, talk) {
        Ok(pam) => pam,
        Err(err) => {
            println!("no {err}");
            return 1;
        }
    };
    match pam.authenticate() {
        Ok(()) => {
            // tickets for network drives and the like get a new life
            // SAFETY: a handle that pam_start gave us
            unsafe { pam_setcred(pam.handle, REFRESH) };
            pam.talk.say("ok", "");
            0
        }
        Err(err) => {
            pam.talk.say("no", &err);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Clone, Default)]
    struct Paper(Rc<RefCell<Vec<u8>>>);

    impl Write for Paper {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn ask(all: &[(c_int, &str)], typed: &'static str) -> (c_int, Vec<Option<String>>, String) {
        let paper = Paper::default();
        let mut talk = Talk { hears: Box::new(typed.as_bytes()), says: Box::new(paper.clone()) };
        let texts: Vec<CString> = all.iter().map(|(_, t)| CString::new(*t).unwrap()).collect();
        let messages: Vec<Message> = all.iter().zip(&texts).map(|((style, _), t)| Message { style: *style, text: t.as_ptr() }).collect();
        let mut all: Vec<*const Message> = messages.iter().map(|m| m as *const _).collect();
        let mut out = ptr::null_mut();
        let status = converse(all.len() as c_int, all.as_mut_ptr(), &mut out, (&raw mut talk).cast());
        let answers = if status != SUCCESS { Vec::new() } else {
            (0..all.len()).map(|i| unsafe {
                let text = (*out.add(i)).text;
                let copy = (!text.is_null()).then(|| CStr::from_ptr(text).to_string_lossy().into_owned());
                libc::free(text.cast());
                copy
            }).collect()
        };
        if status == SUCCESS {
            unsafe { libc::free(out.cast()) };
        }
        let said = String::from_utf8(paper.0.borrow().clone()).unwrap();
        (status, answers, said)
    }

    #[test]
    fn fingers() {
        let dir = std::env::temp_dir().join(format!("runewm-pam-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in [("plain", "auth required pam_unix.so"), ("finger", "# hello\n-auth sufficient pam_fprintd.so"), ("far", "auth include finger"),
            ("not", "#auth sufficient pam_fprintd.so\nsession optional pam_u2f.so\nauth include plain"), ("round", "auth include round\n@include plain")] {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let has: Vec<bool> = ["plain", "finger", "far", "not", "round", "none"].iter().map(|s| finger_in(&[&dir], s)).collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(has, [false, true, true, false, false, false]);
    }

    #[test]
    fn a_conversation() {
        let (status, answers, said) = ask(&[(4, "Hello\nyou"), (1, "Password: "), (3, "Careful"), (2, "Code")], "s3cret ß\n42\n");
        assert_eq!((status, said.as_str()), (SUCCESS, "tell Hello you\nask secret Password:\nwarn Careful\nask plain Code\n"));
        assert_eq!(answers, [None, Some("s3cret ß".into()), None, Some("42".into())]);
        // an empty password is an answer, too
        assert_eq!(ask(&[(1, "Password: ")], "\n").1, [Some(String::new())]);
    }

    #[test]
    fn nobody_answers() {
        assert_eq!(ask(&[(1, "Password: ")], "").0, TALK);
        assert_eq!(ask(&[(1, "Password: ")], "half a passw").0, TALK, "it was cut off");
        assert_eq!(ask(&[(1, "Password: "), (1, "Again: ")], "one\n").0, TALK);
        assert_eq!(converse(0, ptr::null_mut(), ptr::null_mut(), ptr::null_mut()), TALK);
    }

    #[test]
    fn there_are_rules() {
        assert!(rules().is_some());
        assert_eq!(me(), std::env::var("USER").ok().or_else(me));
    }
}
