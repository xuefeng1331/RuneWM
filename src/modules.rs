//! Parts of the bar that show what the user's own commands print.

use std::{
    io::{BufRead, BufReader},
    os::unix::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use smithay::reexports::calloop::channel;
use tracing::warn;

use crate::{config::Place, state::Rune};

/// Nobody can read more than this in a bar.
const LONGEST: usize = 200;

/// What runs for a part now. `None` in the group is nothing, and `true` means it is over for good.
type Running = Arc<Mutex<(Option<i32>, bool)>>;

/// One part at work. It stops when this is dropped.
pub struct Module {
    /// the last line that came
    pub says: String,
    running: Running,
    /// wakes the thread from the pause between two runs
    _wake: mpsc::Sender<()>,
}

impl Module {
    /// One that has nothing to do.
    fn silent() -> Self {
        Self { says: String::new(), running: Running::default(), _wake: mpsc::channel().0 }
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        let mut running = self.running.lock().unwrap();
        running.1 = true;
        if let Some(group) = running.0 {
            // SAFETY: a plain call. The number is taken away before the program is waited for, so it is still ours
            unsafe { libc::kill(-group, libc::SIGTERM) };
        }
    }
}

/// Where a module is kept, by its place among its kind.
type Of = fn(&mut Rune) -> &mut Vec<Module>;

impl Rune {
    /// Starts the commands of the bar, and stops the ones before.
    pub fn start_modules(&mut self) {
        self.modules = self.config.look.own.iter().enumerate()
            .map(|(i, own)| self.start_module(&own.name, own.every, &own.command, false, |state| &mut state.modules, i)).collect();
    }

    /// The same for the widgets on the desktop.
    pub fn start_widgets(&mut self) {
        self.widgets = self.config.widgets.own.iter().enumerate()
            .map(|(i, own)| if own.place == Place::Off { Module::silent() } else {
                self.start_module(&own.name, own.every, &own.command, true, |state| &mut state.widgets, i)
            }).collect();
    }

    /// `whole` is for all that a command prints, and not only its last line.
    pub fn start_module(&self, name: &str, every: u32, command: &str, whole: bool, of: Of, i: usize) -> Module {
        let name = name.to_string();
        let (out, lines) = channel::channel::<String>();
        let (wake, pause) = mpsc::channel::<()>();
        let running = Running::default();
        let whose = running.clone();
        let added = self.handle.insert_source(lines, move |event, _, state| {
            if let channel::Event::Msg(line) = event
                // what an older one still had to say doesn't count
                && let Some(module) = of(state).get_mut(i).filter(|m| Arc::ptr_eq(&m.running, &whose))
                && module.says != line
            {
                module.says = line;
                state.queue_redraw();
            }
        });
        if let Err(err) = added {
            warn!("module {name}: {err}");
        }
        let mut run = self.command("sh");
        run.args(["-c", command]).stdout(Stdio::piped());
        // SAFETY: prctl may be called between fork and exec
        unsafe {
            // it goes when RuneWM goes, however that happens
            run.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) })
        };
        let ours = running.clone();
        std::thread::spawn(move || loop {
            match start(&mut run, &ours) {
                Ok(None) => return,
                Ok(Some(child)) => listen(child, &ours, whole, |line| out.send(line).is_ok()),
                Err(err) => warn!("module {name}: {err}"),
            }
            if pause.recv_timeout(Duration::from_secs(every as u64)) == Err(mpsc::RecvTimeoutError::Disconnected) {
                return;
            }
        });
        Module { says: String::new(), running, _wake: wake }
    }
}

fn start(command: &mut Command, running: &Running) -> std::io::Result<Option<Child>> {
    let mut running = running.lock().unwrap();
    if running.1 {
        return Ok(None);
    }
    let child = command.spawn()?;
    running.0 = Some(child.id() as i32);
    Ok(Some(child))
}

/// Passes on every line until the program is over; or all of it together, up to the end or a form feed.
fn listen(mut child: Child, running: &Running, whole: bool, mut say: impl FnMut(String) -> bool) {
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut line = Vec::new();
    let end = if whole { b'\x0c' } else { b'\n' };
    // a program that never ends its line can't fill the memory
    while std::io::Read::take(&mut reader, 64 * 1024).read_until(end, &mut line).is_ok_and(|n| n > 0) {
        let all = String::from_utf8_lossy(&line);
        let text = if whole { all.trim_end_matches(['\x0c', '\n']).to_string() } else {
            all.trim().chars().filter(|c| !c.is_control()).take(LONGEST).collect()
        };
        line.clear();
        if !text.is_empty() && !say(text) {
            break;
        }
    }
    // SAFETY: plain calls on our own memory; this waits, but leaves the number with the program
    unsafe { libc::waitid(libc::P_PID, child.id(), &mut std::mem::zeroed(), libc::WEXITED | libc::WNOWAIT) };
    running.lock().unwrap().0 = None;
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_and_programs_go() {
        let run = |text: &str, running: &Running| start(Command::new("sh").args(["-c", text]).stdout(Stdio::piped()).process_group(0), running);
        let running = Running::default();
        let mut said = Vec::new();
        listen(run("echo a; echo; printf '\\tb\\033\\n'; printf c", &running).unwrap().unwrap(), &running, false, |l| { said.push(l); true });
        assert_eq!((said.as_slice(), running.lock().unwrap().0), (&["a".to_string(), "b".into(), "c".into()][..], None));

        // all of it at once, page by page
        said.clear();
        listen(run("printf ' a\\n\\033[1mb\\n\\n\\fc'", &running).unwrap().unwrap(), &running, true, |l| { said.push(l); true });
        assert_eq!(said, [" a\n\u{1b}[1mb", "c"]);

        // dropping it ends the program, and no other one starts
        let child = run("sleep 60 | cat", &running).unwrap().unwrap();
        let module = Module { says: String::new(), running: running.clone(), _wake: mpsc::channel().0 };
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(50)); drop(module) });
        listen(child, &running, false, |_| true);
        assert!(run("echo", &running).unwrap().is_none());
    }
}
