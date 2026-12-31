[RuneWM](../README.md) › [Wiki](README.md) › **Configuration Files**

# Configuration Files

Everything RuneWM knows about you is in one text file:

```sh
~/.config/runewm/config
```

It's made at the first start, with every setting in it, its values, and a line that explains it. All of them have a `#` in front, which means "as usual". On every page, the ones that most people want come first, and below the line *for runesmiths* are the finer ones. Take the `#` away and
change the value.

```
# Pixels between windows: 0 to 40
gaps = 14
```

## The rules

- One setting per line: `key = value`.
- **Saving is enough.** RuneWM reads the file again by itself.
- A line that starts with `#` is a comment. Only whole lines: `gaps = 8 # nice` doesn't work, because `#` is also how colors start.
- If a setting is there twice, the last one counts. Except for the ones that can be there many times: `bind`, `rule`, `module`, `module_click`, `start`, `env`, `on`.
- Quotes keep spaces at the ends: `wallpaper_letters = " .:-=+*#%@"`.
- `~/` is your home folder. A name without a path is a file next to the config.
- A mistake gets a message on the screen with the number of the line. The line is ignored, and everything else counts. The message goes when the line is right.

You can't break anything with it. If you managed to anyway, move the file away and RuneWM makes a new one:

```sh
mv ~/.config/runewm/config ~/.config/runewm/config.broken
```

## The file and the settings window

They are the same thing. The window changes the line in the file, and the file changes what the window shows. Use both, even at the same time.

The window only touches the line it changes. Your comments, your order and your empty lines stay.

## Splitting it

```
include = look.conf
include = keys.conf
include = ~/dotfiles/runewm/work.conf
include = conf.d
```

- `include` reads another file as if it stood right there. Later lines win.
- A folder means every file in it that ends in `.conf`, sorted by name.
- Names are relative to the file they stand in.
- All of them are watched. Save any, and it shows.
- Up to ten files deep, up to 1 MB each. A file that includes itself gets you a message, not an endless loop.

If you change something in the settings window that an included file has set, the new line goes into your own config, after the `include`. The included file isn't touched, so a rice you downloaded
stays as it was.

> **A good split:** `config` for your keyboard, your monitor and your programs, `look.conf` for everything that has to do with looks. Then you can put `look.conf` on GitHub and nobody has to
> have your keyboard layout.

## Words of your own

For things you write more than once:

```
$pink = #ff9ec4
$blue = #9fd8ff
$menu = kitty --class menu

accent = $pink
frame_colors = $pink $blue 45deg
bind = super+p = run $menu htop
```

Letters, digits and `_`. Included files know them too, whether they come before or after. `$` followed by something that isn't one of your words stays as it is, so
`$HOME` and `$(date)` in commands still work.

## All files

| File | What's in it |
| --- | --- |
| `~/.config/runewm/config` | your settings |
| `~/.config/runewm/themes/` | your themes, one file each. See [Themes and Colors](Themes-and-Colors.md) |
| `~/.config/runewm/*.frag` | your shaders, if you have some. See [Shaders](Shaders.md) |
| `~/.local/state/runewm/log` | what happened since the start |
| `~/.local/state/runewm/log.old` | what happened the time before. Look here after a crash |
| `$XDG_RUNTIME_DIR/runewm-*.sock` | where `runewm msg` talks to |

If `XDG_CONFIG_HOME` or `XDG_STATE_HOME` are set, those are used instead.

## Variables for apps

```
env = EDITOR=nano
env = MOZ_ENABLE_WAYLAND=1
```

For everything RuneWM starts. They count for apps you start from then on.

RuneWM itself listens to two:

| Variable | |
| --- | --- |
| `RUNEWM_CARD=/dev/dri/card1` | which graphics card. See [Hardware](Hardware.md) |
| `RUNEWM_SOFTWARE=1` | draw without a graphics card. Only for hidden test sessions |

## Programs that start with it

```
start = fcitx5 -d
start = nm-applet
start = kitty --title main
```

They start once, when RuneWM starts. As long as you have no `start` line, RuneWM starts Fcitx and a password prompt for you if they're installed. Your own lines **replace** those, so put them
back in if you need them. An empty `start =` starts none of them.

Then there are apps that ask for it themselves, such as a chat where you turned on "start at login". They leave a file in `~/.config/autostart`, and RuneWM starts them, too.
What one of your `start` lines starts already isn't started twice. `start_apps = off` ends all of this.
