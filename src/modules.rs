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

use crate::state::Rune;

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

impl Rune {
    /// Starts the commands of the bar, and stops the ones before.
    pub fn start_modules(&mut self) {
        self.modules = (0..self.config.look.own.len()).map(|i| self.start_module(i)).collect();
    }

    fn start_module(&self, i: usize) -> Module {
        let own = self.config.look.own[i].clone();
        let (out, lines) = channel::channel::<String>();
        let (wake, pause) = mpsc::channel::<()>();
        let running = Running::default();
        let whose = running.clone();
        let added = self.handle.insert_source(lines, move |event, _, state| {
            if let channel::Event::Msg(line) = event
                // what an older one still had to say doesn't count
                && let Some(module) = state.modules.get_mut(i).filter(|m| Arc::ptr_eq(&m.running, &whose))
                && module.says != line
            {
                module.says = line;
                state.queue_redraw();
            }
        });
        if let Err(err) = added {
            warn!("module {}: {err}", own.name);
        }
        let mut command = self.command("sh");
        command.args(["-c", &own.command]).stdout(Stdio::piped());
        // SAFETY: prctl may be called between fork and exec
        unsafe {
            // it goes when RuneWM goes, however that happens
            command.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) })
        };
        let ours = running.clone();
        std::thread::spawn(move || loop {
            match start(&mut command, &ours) {
                Ok(None) => return,
                Ok(Some(child)) => listen(child, &ours, |line| out.send(line).is_ok()),
                Err(err) => warn!("module {}: {err}", own.name),
            }
            if pause.recv_timeout(Duration::from_secs(own.every as u64)) == Err(mpsc::RecvTimeoutError::Disconnected) {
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

/// Passes on every line until the program is over.
fn listen(mut child: Child, running: &Running, mut say: impl FnMut(String) -> bool) {
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut line = Vec::new();
    // a program that never ends its line can't fill the memory
    while std::io::Read::take(&mut reader, 64 * 1024).read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        let text: String = String::from_utf8_lossy(&line).trim().chars().filter(|c| !c.is_control()).take(LONGEST).collect();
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
        listen(run("echo a; echo; printf '\\tb\\033\\n'; printf c", &running).unwrap().unwrap(), &running, |l| { said.push(l); true });
        assert_eq!((said.as_slice(), running.lock().unwrap().0), (&["a".to_string(), "b".into(), "c".into()][..], None));

        // dropping it ends the program, and no other one starts
        let child = run("sleep 60 | cat", &running).unwrap().unwrap();
        let module = Module { says: String::new(), running: running.clone(), _wake: mpsc::channel().0 };
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(50)); drop(module) });
        listen(child, &running, |_| true);
        assert!(run("echo", &running).unwrap().is_none());
    }
}
