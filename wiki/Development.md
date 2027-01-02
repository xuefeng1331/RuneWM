[RuneWM](../README.md) › [Wiki](README.md) › **Development**

# Development

For people who want to know how it works, fix something, or build their own.

## Is it made from scratch?

Yes. It isn't a fork, and there's no Hyprland, Sway or dwm in it. The desktop, the windows, the bar, the menus, the settings, the notifications, the letters and the effects are about 25,100 lines of Rust in `src/`.

It stands on libraries, like every Wayland desktop:

| | Does |
| --- | --- |
| [Smithay](https://github.com/Smithay/smithay) | speaks the Wayland protocol and talks to the kernel. niri and COSMIC use it, too |
| Mesa or NVIDIA's driver | the graphics card |
| `libinput`, `libseat`, `xkbcommon` | mouse, keyboard, and the right to use them |
| PipeWire | sharing the screen |
| Xwayland | X11 apps |

`vendor/smithay` is Smithay 0.7.1 with a few fixes, most of them against apps that send nonsense. Each is marked with `runewm:`.

## Finding your way

| File | What's in it |
| --- | --- |
| `main.rs`, `state.rs` | the start, and everything RuneWM knows |
| `backend/` | the real screen (`drm`), a window (`winit`), nothing at all (`headless`, for tests) |
| `shell.rs`, `layout.rs`, `snap.rs` | windows, tiles, snapping |
| `handlers.rs`, `xwayland.rs` | what apps ask for, over Wayland and X11 |
| `input.rs`, `keys.rs` | keyboard and mouse, and the shortcuts |
| `render.rs`, `motion.rs`, `shapes.rs`, `*.frag` | drawing, moving, and the shaders |
| `text.rs`, `canvas.rs`, `frame.rs` | letters, pictures made of letters, frames |
| `ui.rs`, `bar.rs`, `drops.rs`, `menu.rs`, `panel.rs`, `notes.rs` | the bar, its menus, all other menus, the settings, the notifications |
| `bus.rs`, `net.rs`, `blue.rs`, `tray.rs`, `ime.rs`, `players.rs`, `sound.rs` | who the menus of the bar talk to |
| `desk.rs`, `files.rs`, `widgets.rs` | what lies on the wallpaper |
| `settings.rs`, `config.rs`, `source.rs` | the table of all settings, what they mean, and the files |
| `rules.rs`, `news.rs`, `ipc.rs`, `modules.rs` | rules, events, `runewm msg`, your parts of the bar |
| `share.rs`, `cast.rs`, `screencopy.rs` | screen sharing and screenshots |
| `session.rs`, `bridge.rs`, `display.rs` | the message bus, the shared password store, the monitor |
| `gate.rs`, `pam.rs`, `lock.rs`, `logind.rs` | our lock screen, who checks the password, lock screens of others, locking before sleep |

**A new setting** is one line in `settings.rs`, a field in `config.rs`, and the place where it does something. The settings window, the file, `runewm msg` and the [reference](Settings-Reference.md) come from that one line.

## Building

```sh
cargo build                 # quick to build, slow to run
cargo build --release       # the other way round
cargo clippy
```

Try it in a window: `target/debug/runewm` in any terminal.

## Tests

```sh
cargo test                  # the small ones
tests/run.py                # hidden sessions with real apps
tests/run.py t_snap         # one file
tests/run.py settings       # everything with that word in its name
tests/vm/run.py             # a virtual PC with a monitor of its own, needs QEMU
```

GitHub runs the small tests, clippy and the hidden sessions on every push and pull request. It has no graphics card, so Mesa draws everything with the processor there. What needs
a real card, a virtual PC or a big program such as Chromium runs on my PC before every version.

`tests/run.py t_speed` measures how long frames take with 1, 50 and 100 windows, what RuneWM does while nobody touches anything, and its memory. It fails if a number gets
about twice as bad as it was. Do that one with `RUNEWM=target/release/runewm`, and with nothing else running.

A hidden session is a whole RuneWM without a screen. The tests move its mouse, press its keys, open windows and look at the pictures. It has its own home, its own message bus and a few harmless apps, so it can't reach your desktop.

Most of them need `gtk4` with `python-gobject`, and the X11 ones `python-xlib`. A test that needs a program you don't have is skipped, and it says so.

**About memory:** all hidden tests together need about 3 GB, and `systemd-run` stops them at 5. The last line of a run says how much it was. Tests that misbehave on purpose, like windows
as big as a football field, only run in the virtual PC. Whatever a test started ends together with it. If you write a nasty one, put it in there, too.

## Reporting a bug

[Open an issue](https://github.com/xuefeng1331/RuneWM/issues) with:

1. what you did, and what happened,
2. `~/.local/state/runewm/log`, or `log.old` if you had to start again. **Have a look through it first**: names of programs and files can be in there,
3. your graphics card.

More details in the log:

```sh
RUST_LOG=runewm=debug runewm
```

## Changing something

Pull requests are welcome. Small ones have it easier. `cargo test`, `cargo clippy` and `tests/run.py` should be happy, and something new should bring a test.
