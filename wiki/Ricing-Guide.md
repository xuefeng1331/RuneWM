[RuneWM](../README.md) › [Wiki](README.md) › **Ricing Guide**

# Ricing Guide

*Ricing* is making your desktop look the way nobody else's does. This page goes from the usual look to something of your own, one step at a time. Every step works
without the others, so stop wherever you like it.

If you'd rather start from something finished, put on one of the eleven [Looks](Looks.md) with a click, or take one of the [Rices](Rices.md), and change it until it's yours. That's how everybody does it.

## Before you start

Two windows next to each other: your editor with `~/.config/runewm/config`, and anything else to look at. RuneWM reads the file again **every time you save it**. No restart, no
reload shortcut. If a line is wrong, a message says which one and why, and the rest still counts.

```sh
cp ~/.config/runewm/config ~/.config/runewm/config.before   # so you can always go back
```

Turn on **Runesmith** in the settings (`Super+comma`, at the top) if you prefer clicking. It shows everything this page talks about.

> **Tip:** put your look in a file of its own, `~/.config/runewm/look.conf`, and write `include = look.conf` in the config. Then trying another rice is changing
> one line, and your shortcuts don't move. See [Configuration Files](Configuration-Files.md).

## 1. Colors

Pick a theme that is close, then change single colors:

```
theme = mocha
accent = #f5c2e7
accent2 = #89b4fa
background = #11111b
```

- `accent` is the most important color. It's the active window, the buttons, the current workspace. If you only change one, change this one.
- `accent2` is where color blends end. Close to `accent` looks calm, far away is louder.
- `alert` should shout. Don't make it pretty.

When you like it, press **Save the colors as a theme** on the page **Theme**. Then it has a name and you can give it to a friend. See [Themes and Colors](Themes-and-Colors.md).

## 2. The wallpaper

```
wallpaper = ~/Pictures/mountain.jpg
wallpaper_letters = " .:-=+*#%@"
```

Your picture gets painted with colored letters. The first letter is for the darkest places, the last for the brightest. Few letters look rough, many look
fine. `" ░▒▓█"` looks like an old game.

`wallpaper_colors = theme` paints it in your colors, so it fits from the first second. If you want just the picture, `wallpaper_as = picture`. If you want your own text art, give it a `.txt` file. See [Wallpaper and Snow](Wallpaper-and-Snow.md).

## 3. Room to breathe

```
gaps = 14
gaps_out = 6
bar_margin = 10
```

This changes more than any color. `0` everywhere is serious work. `8` is the usual. `14` and more is for screenshots, and for people with big monitors.

Make `bar_margin` about as big as the gap at the edge, and everything lines up.

## 4. The frame

```
frame = round
radius = 14
border = 2
frame_colors = #f5c2e7 #cba6f7 #89b4fa 45deg
frame_colors_inactive = #45475a80
```

Up to four colors and an angle. Two more letters at the end of a color make it see-through. `frame_spin = 12` lets the light travel around once in twelve seconds. It's lovely, and it draws
all the time, so not on battery.

Or make the frame out of letters:

```
frame = own
frame_text = ┌─┐│┘─└│
```

See [Frames and Titles](Frames-and-Titles.md).

## 5. Things on the desktop

```
widget_clock = topleft
widget_clock_style = runes
widget_frame = none
icons_look = letters
```

A big clock on a calm wallpaper is half a rice already. Widgets without a frame look like they're part of the picture. Your own ones can show whatever a command
prints, with colors. See [Desktop Icons and Widgets](Desktop-Icons-and-Widgets.md).

## 6. Shadows

```
shadow = 40
shadow_strength = 45
shadow_color = #000000
```

Give it the color of your accent and strength 70, and you have a glow.

## 7. The bar

Look at each part and ask if you ever read it. Take out what you don't.

```
bar_style = pills
bar_left = workspaces
bar_center = clock
bar_right = volume settings power
workspace_letters = 一二三四五六七八九十
clock = %H:%M
```

Then add what *you* want to know: [The Bar](The-Bar.md) has parts for the weather, the song, the graphics card and more.

## 8. How things move

```
open = runes
close = runes
letters = 花桜春風月雪
curve = 0.34 1.56 0.64 1
speed = 1.2
```

Windows are written into place with your letters. The curve is the feeling: the one above goes a bit too far and swings back. `0.2 0 0 1` is fast and quiet. See [Animations](Animations.md).

`open_from` and `close_to` say where things come from and where they go. `runes_pattern = spiral` and `runes_colors` are for showing off.

Slow animations are nice for a week. Then you'll want `speed = 1.5`.

## 9. The deep end

- One app looks different: `rule = app:kitty frame=double accent=#ff9ec4` in [Window Rules](Window-Rules.md).
- The whole screen behind a shader, like an old tube: [Shaders](Shaders.md).
- Colors that follow the time of day, a sound when a window opens, a border that turns red in a mode: [Scripting](Scripting.md).

## 10. Everything around it

RuneWM draws itself. Your apps draw themselves. For a desktop that looks like one thing, give these the same colors and font:

| What | Where |
| --- | --- |
| terminal | its own config: `kitty.conf`, `foot.ini`, `alacritty.toml` |
| GTK apps | `nwg-look` |
| Qt apps | `qt6ct` |
| the pointer | `cursor` and `cursor_size` |
| the lock screen | `hyprlock.conf` |
| fastfetch | RuneWM's rock is in `/usr/share/runewm/logo.ansi`: `fastfetch --file-raw /usr/share/runewm/logo.ansi` |

## What makes it look good

After looking at far too many desktops:

1. **Three colors.** One for the background, one for text, one that shines. A fourth is allowed to warn.
2. **One idea.** Winter. An old terminal. Paper. When you don't know what to do with the bar, ask the idea.
3. **The same roundness everywhere.** Round windows with a square bar look like an accident.
4. **Readable first.** You'll look at the screenshot for a minute and at the text all day.

## Keep it

Type a name on the page **Looks** and save. From now on you can try other things and come back with a click. See [Looks](Looks.md).

## Show it

`Shift+Print` takes the picture. If you made something nice, [open an issue](https://github.com/xuefeng1331/RuneWM/issues) with the picture and your file from `~/.config/runewm/looks`. The good ones go to [Rices](Rices.md).
