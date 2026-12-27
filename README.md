# glyphwm

A window manager made of text. The bar, the frames, the menus, the wallpaper: all letters on a grid.
The apps inside are normal apps. Browser, games, videos, the mouse, everything works as usual.

It's written in Rust, for Wayland. X11 apps run through Xwayland.

## Try it in a window

```sh
cargo build --release
target/release/glyphwm
```

Super belongs to the desktop around it, so use Alt for the shortcuts in here.

## Run it for real

1. Press Ctrl+Alt+F3 and log in.
2. Run `~/YukiApp/glyphwm/target/release/glyphwm`

Ctrl+Alt+Backspace leaves. Ctrl+Alt+F1 goes back to the other desktop without closing this one.
If something goes wrong, the reason is in `~/.local/state/glyphwm/log`. The log from the time before is `log.old`.

## Keys

| Keys | What happens |
|---|---|
| Super+Enter, E, W | terminal, files, browser |
| Super+Space | start an app |
| Alt+Tab | pick a window |
| Super+Q | close. With Shift: kill |
| Super+F | full screen. With Shift: maximize |
| Super+Alt+Space | float or tile |
| Super+J | flip the split |
| Super+C | centre a floating window |
| Super+arrows | go to the window over there. With Shift: swap with it |
| Super+1 to 0 | workspace. With Shift: take the window along. With Alt: send it there |
| Super+Tab | the workspace from before |
| Super+M | minimize. With Shift: bring them back |
| Super+D | show the desktop |
| Super+L | lock |
| Print | picture of a part. With Shift: the screen. With Ctrl: the window |
| Ctrl+Alt+Delete | the power menu |
| Ctrl+Alt+Backspace | leave |

With the mouse: drag a title to move, an edge to resize. Super+drag works anywhere in a window,
left button to move, right button to resize. Super+wheel goes through the workspaces.

## Settings

`~/.config/glyphwm/config`, one `key = value` per line. All of them, with what they are now:

```
terminal = kitty
files = dolphin
browser = chromium
lock = hyprlock
keyboard = us
cursor = Chibi-Chisa-BLZ-x-VSThemesORG
cursor_size = 48
start = fcitx5 -d
env = NAME=value
```

`start` and `env` can be there more than once. An empty `start =` starts nothing.

## Tests

```sh
cargo test
tests/run.py        # hidden sessions, nothing shows on your screen
tests/vm/run.py     # a virtual PC with its own monitor, needs QEMU
```

`vendor/smithay` is Smithay 0.7.1 with a few fixes, each marked with `glyphwm:`.
