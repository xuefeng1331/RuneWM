# RuneWM

A window manager with letters in its blood. The wallpaper is made of text, windows are written into place rune by rune
and crumble back into runes when you close them. Yes, it snows. The snow is text too.
The apps inside are normal apps. Browser, games, videos, the mouse, everything works as usual.

It's written in Rust, for Wayland. X11 apps run through Xwayland.

## Try it in a window

```sh
cargo build --release
target/release/runewm
```

Super belongs to the desktop around it, so use Alt for the shortcuts in here.

## Run it for real

1. Press Ctrl+Alt+F3 and log in.
2. Run `~/YukiApp/runewm/target/release/runewm`

Ctrl+Alt+Backspace leaves. Ctrl+Alt+F1 goes back to the other desktop without closing this one.
If something goes wrong, the reason is in `~/.local/state/runewm/log`. The log from the time before is `log.old`.

## Keys

| Keys | What happens |
|---|---|
| Super+Enter, E, W | terminal, files, browser |
| Super+Space | start an app |
| Alt+Tab | pick a window |
| Super+comma | settings |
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

## Make it yours

Press Super+comma, or click the gear in the bar. Left and right change a value, and you see it at once.

Everything else is in `~/.config/runewm/config`. The first start writes it, with every setting in it and what it can be.
Take the `#` away in front of a line, change it, save. No restart.

```
theme = sakura
accent = #ff8fc7
wallpaper = ~/Pictures/cat.jpg
frame = double
gaps = 16
bar = bottom
clock = %H:%M
open = pop
bind = super+g = run steam
bind = super+q =
```

- **Themes:** yuki, mocha, nord, tokyo, gruvbox, rose, sakura, matrix, amber, paper. Any colour can be changed on top.
- **Wallpaper:** mountains, stars, runes, plain, or any picture. A picture gets turned into letters, cats included.
- **Frames:** round, square, double, or retro, which is how it looked in the beginning.
- **Bar:** top, bottom or off, as pills, solid or slim. You pick what is in it, and where.
- **Motion:** how windows open and close and how workspaces change, how fast, or `animations = off`.
- **Keys:** `bind = keys = what to do`. `run` starts any command. Nothing after the `=` takes a shortcut away.

A line it doesn't understand gets a message on the screen, and the rest still counts.

`start` and `env` can be there more than once. An empty `start =` starts nothing.

## Tests

```sh
cargo test
tests/run.py        # hidden sessions, nothing shows on your screen
tests/vm/run.py     # a virtual PC with its own monitor, needs QEMU
```

`vendor/smithay` is Smithay 0.7.1 with a few fixes, each marked with `runewm:`.
