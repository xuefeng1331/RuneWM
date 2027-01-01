<p align="center"><img src="data/logo.png" width="320" alt="A gold rock made of letters, with the red rune Tiwaz carved into it"></p>

# RuneWM

A window manager with letters in its blood. The wallpaper is made of text, windows are written into place rune by rune
and crumble back into runes when you close them. Yes, it snows. The snow is text too.
The apps inside are normal apps. Browser, games, videos, the mouse, everything works as usual.

It's written in Rust, for Wayland. X11 apps run through Xwayland. It isn't a fork of anything: the windows, the bar, the
menus and the settings are its own, on top of the [Smithay](https://github.com/Smithay/smithay) library.

The rune on the rock is Tiwaz, the one of Týr. He stands for courage. You need some to run a window manager this young.

| ![Mountains and a moon made of letters](wiki/images/desktop.webp) | ![Old gold, runes and a tree](wiki/images/rice-futhark.webp) | ![Ink on paper](wiki/images/rice-paper.webp) |
|:---:|:---:|:---:|
| how it starts | [futhark](wiki/Rices.md#futhark) | [paper](wiki/Rices.md#paper) |
| ![Icons, a clock made of runes, and other widgets](wiki/images/widgets.webp) | ![Sound, network and notifications in the bar](wiki/images/bar-menus.webp) | ![Pink stars](wiki/images/rice-sakura.webp) |
| [icons and widgets](wiki/Desktop-Icons-and-Widgets.md) | [the menus of the bar](wiki/The-Bar.md) | [sakura](wiki/Rices.md#sakura) |

## Is it for you?

What you get is the rock, not the statue. It works from the first minute, but it only gets good once you've carved your
own thing into it. That's called ricing, and it's the whole point here.

If you can spend an evening moving a clock by four pixels, welcome home. Start with the [Ricing Guide](wiki/Ricing-Guide.md).
If you want a desktop that's finished and leaves you alone, take KDE or GNOME. They're great at that, and nobody will be mad.

## Get it

On Arch, CachyOS, EndeavourOS and their friends:

```sh
curl -fsSL https://raw.githubusercontent.com/xuefeng1331/RuneWM/main/install.sh | bash
```

![The installer](wiki/images/installer.webp)

It asks what you want, shows you the plan, and changes nothing before you agree. Restart, and it's there.
`sudo pacman -R runewm` takes all of it away again.

Another system, or you like compilers? [Build it yourself](wiki/Installation.md#building-it-yourself).

### Or just look at it first

Build it, and `target/release/runewm` in a terminal opens it in a window. Super belongs to the desktop around it, so use Alt for the
shortcuts in there.

For the real thing without installing, press Ctrl+Alt+F3, log in and run the same command. Your other desktop stays
where it is, and Ctrl+Alt+F1 takes you back to it.

If something goes wrong, the reason is in `~/.local/state/runewm/log`. The log from the time before is `log.old`.

## Keys

| Keys | What happens |
|---|---|
| Super+Enter, E, W | terminal, files, browser |
| Super+Space | start an app |
| Super+\` (the key above Tab) | a terminal that comes when called, and goes away again |
| Alt+Tab | pick a window |
| Super+comma | settings |
| Super+Q | close. With Shift: kill |
| Super+F | full screen. With Shift: maximize |
| Super+Alt+Space | float or tile |
| Super+J | flip the split |
| Super+C | centre a floating window |
| Super+T | keep a window over all others, or stop that |
| Super+Ctrl+Alt+arrows | put the window on that side of the screen |
| Super+arrows | go to the window over there. With Shift: swap with it |
| Super+1 to 0 | workspace. With Shift: take the window along. With Alt: send it there |
| Super+Tab | the workspace from before |
| Super+M | minimize. With Shift: bring them back |
| Super+D | show the desktop |
| Super+O | all workspaces at once |
| Super+G | another layout for the tiles |
| Super+Ctrl+1 … 9 | what is in the dock, once you turned it on |
| Super+A | the control center: switches, sliders, music and what you missed |
| Super+B | walk along the bar with the arrow keys |
| Super+V | what you copied before |
| Super+Ctrl+wheel | magnify the screen. Super+Backspace: back to normal |
| Super+Shift+C | pick a color from the screen |
| Super+L | lock |
| Print | picture of a part. With Shift: the screen. With Ctrl: the window |
| Ctrl+Alt+Delete | the power menu |
| Ctrl+Alt+Backspace | leave |

With the mouse: drag a title to move, an edge to resize. Super+drag works anywhere in a window,
left button to move, right button to resize. Super+wheel goes through the workspaces.

While you drag, a picture of the place shows where the window will land. Throw it at an edge for half the screen,
at a corner for a quarter, at the top for all of it. Drop a tiled window on another one to choose its side.
Floating windows stick to edges and to each other when they get close.

Dialogs and warnings stay on top of the window they belong to. They can't hide behind it anymore.

## Record or share the screen

In OBS, add the source **Screen Capture (PipeWire)**. In a call, share your screen as usual.
RuneWM asks what the app may see: the screen or one window. A red sign in the bar shows that someone is watching.
Click it to see who, and to stop them.

## Make it yours

Press Super+comma, or click the gear in the bar. There is a page for everything, and what you change shows at once.

- **Looks** comes first: eleven ready-made desktops. Click one and wear it, or go back to the one before.
  What you have set yourself stays, such as your sigil and the size of your icons. Save your own look and give it to a friend.
- Type to search. All pages, all settings, even your shortcuts.
- Left and right change a value. Enter opens the list, where you can also type. Delete goes back to the usual one.
- **↺ Reset** at the top right does that for one setting, a page or everything, and can be undone.
- Every setting has a line that says what it does. **Descriptions** at the top turns those lines off.
- **Runesmith** next to it shows the deep end: whatever has to be written in a certain way, only fine-tunes something else,
  or can make things look broken. Leave it off and nobody will ever bother you with it.
- Tab goes to the next page. Escape goes one step back.
- On **Shortcuts**, press Enter on a line, then the new keys.
- A new screen size, rate, scale or rotation asks if you can still see it. No answer in 12 seconds, and it goes back.

It all ends up in `~/.config/runewm/config`, a plain text file with every setting in it. Edit it there if you like that more.
Saving is enough, no restart. A line it doesn't understand gets a message on the screen, and the rest still counts.

### Two kinds of desktop

**Window mode** in the settings: tiles that share the screen, like Hyprland, or free windows that lie on top of each other, like Windows.
You can change it whenever you want, and your windows come along. Tiles come in six layouts, from halves to tabs.

The bar goes on any side of the screen. Its parts have menus for sound (each app has its own slider), Wi-Fi, Bluetooth, tray icons, notifications,
music and a calendar. Turn on what you need.

### The desktop itself

Files, folders and apps can lie on the wallpaper, drawn with letters if you like. Drag them into apps, or drag files out of apps onto the desktop.
Right click an empty spot for everything else: a big clock, a calendar,
notes, a to-do list, a timer, the weather, or a widget of your own.

```
widget_clock = top
widget_countdown = bottomleft
widget_weather = topright
widget_weather_place = Hanoi
corner_topleft = apps
```

### How things appear

Written rune by rune, rolled out like a scroll, torn like a bad TV signal, and more. Each of them can come from any side, from the middle,
from the corners, like doors, or from your mouse. `auto` looks at where things are: a menu comes out of its button, on whichever
side your bar is.

```
open = unroll
open_from = top
close = runes
close_to = pointer
runes_pattern = spiral
```

`calm = on` stops all of that and only fades.

### Things nobody picked for you

The lists in the settings are only ideas. All of this can be your own:

```
frame = own
frame_text = /~\|/~\|
buttons = text
button_text = [_] [+] [x]
title_text = « {app} ᛫ {title} »
letters = 雪風月花
snow_letters = ♥ ♡ ·
wallpaper = ~/art/cat.txt
curve = 0.34 1.56 0.64 1
snap_left = 0 0 33 100
```

- **Frames** are eight letters: top left, top, top right, right, bottom right, bottom, bottom left, left.
- **letters** are what windows and menus are made of while they open and close.
- **Wallpaper** can be one of seven drawings (some of them move), a picture that gets turned into letters (cats included), or your own text art.
- **Curve** is how things move, the same four numbers as in CSS. Above 1 it swings.
- **Snap zones** are left, top, width and height in percent.

### Themes

Yuki, mocha, nord, tokyo, gruvbox, rose, sakura, phosphor, amber, paper. Or change the colors in the settings and pick
**Save the colors as a theme**. It becomes a file in `~/.config/runewm/themes/`, ready to give to a friend.

### Your own parts of the bar

A name, a number of seconds, and a command. Whatever it prints is in the bar.

```
module = home 60 df -h --output=avail ~ | tail -1
module_click = home dolphin
bar_right = home cpu ram volume settings power
```

A command that keeps running can print a new line whenever it likes.

### Rules for windows

Whose window it is, then what happens to it when it opens.

```
rule = app:mpv float top size 40% 40% at 58% 56%
rule = title:"my film" opacity 90
rule = app:steam workspace 5 stay
```

They know `float`, `tile`, `top`, `maximize`, `fullscreen`, `workspace`, `stay`, `size`, `at` and `opacity`.

### Shortcuts

```
bind = super+g = run steam
bind = super+f7 = set gaps +4
bind = super+f8 = set snow toggle
bind = super+q =
```

`run` starts any command, `set` changes any setting, and nothing after the `=` takes a shortcut away.
From a terminal or a script, `runewm msg do set theme sakura` does the same.

`start` and `env` can be there more than once. An empty `start =` starts nothing.

### All the way down

Your own shaders, a look for a single app, key modes, pockets, scripts that listen to what happens,
a config split over many files. The [wiki](wiki/README.md) has all of it, with whole
desktops to copy.

## What it runs on

- **Graphics:** NVIDIA, AMD and Intel, with the normal kernel drivers and Mesa or NVIDIA's own. It needs OpenGL ES 2.
  With more than one card it takes the one your monitor is plugged into. `RUNEWM_CARD=/dev/dri/card0` picks another.
- **Processor:** anything 64-bit that Rust and your distribution run on. Intel or AMD makes no difference.
- **Laptops:** brightness uses the lamp of the screen itself, and the bar shows the battery and warns before it's empty.
- One monitor at a time, for now.

To be fair to you: it was built and tried on one NVIDIA card. Mesa, the driver for AMD and Intel, was tested without a
card and in a virtual PC. If yours acts up, [say so](https://github.com/xuefeng1331/RuneWM/issues) and add the log.

## Tests

```sh
cargo test
tests/run.py        # hidden sessions, nothing shows on your screen
RUNEWM_SOFTWARE=1 tests/run.py t_look    # the same on Mesa, without a graphics card
tests/vm/run.py     # a virtual PC with its own monitor, needs QEMU
```

A hidden session is a small world of its own: its own home, its own message bus and a few harmless apps. It can't see your
desktop, so it can't break it. All of the tests together need about 3 GB of memory, and they aren't allowed more than 5.

`vendor/smithay` is Smithay 0.7.1 with a few fixes, each marked with `runewm:`.

## License

MIT. Smithay has its own, in `vendor/smithay/LICENSE.txt`, which is MIT too.
