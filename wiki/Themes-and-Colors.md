[RuneWM](../README.md) › [Wiki](README.md) › **Themes and Colors**

# Themes and Colors

## The ten themes

![All ten themes with their nine colors](images/themes.webp)

From left to right: `background`, `surface`, `raised`, `line`, `text`, `dim`, `accent`, `accent2`, `alert`.

`theme = sakura`, or `←` and `→` on **Theme** in the settings.

## The nine colors

| Key | Where you see it |
| --- | --- |
| `background` | the wallpaper behind the letters, and what an app leaves empty |
| `surface` | the bar, menus, notifications |
| `raised` | buttons, and whatever is marked or under the mouse |
| `line` | frames of windows that aren't active, and lines between things |
| `text` | text |
| `dim` | text that matters less |
| `accent` | the active window, the current workspace, switches |
| `accent2` | the other end of color blends |
| `alert` | warnings, and the button that closes |

Write them with six digits, as `#9fd8ff`. A color in your config lies on top of the theme. Leave it empty to get the theme's back:

```
theme = nord
accent = #ff9ec4
```

In the settings, `Enter` on a color opens three sliders: hue, strength and light.

## All colors at once

You like a theme, but not quite? Three sliders bend all of it:

```
theme_hue = 40
theme_strength = 70
theme_contrast = 15
```

- `theme_hue` turns every color around the color wheel, from -180 to 180. Warnings stay red. A green warning would be a bad joke.
- `theme_strength` goes from 0 (grey) over 100 (as it is) to 200 (loud).
- `theme_contrast` puts text further away from what's behind it, or closer.

Only a contrast far below 0 makes text hard to read. Try `theme = nord` with a strength of 0 for a rainy day.

## Your own theme

A file in `~/.config/runewm/themes/`. Its name is the name of the theme, without any ending.

```
# ~/.config/runewm/themes/coffee
background = #1a1410
surface = #241c16
raised = #3d3026
line = #5a4738
text = #f0e4d7
dim = #a08d7b
accent = #d4a373
accent2 = #a98467
alert = #e76f51
```

```
theme = coffee
```

Colors you leave out are those of `yuki`. The file is read again when you save it, so keep it open and play.

The quick way: change the colors in the settings, then press **Save the colors as a theme** on the page **Look**.

### Making one that works

- **Start with the background**, very dark or very light. Then make `surface`, `raised` and `line` from it, each a small step away. Same hue, a bit more light each time.
- **Don't take pure gray.** A little bit of your accent in it makes it look chosen instead of forgotten.
- **`text` on `surface`** has to be easy to read. `dim` on `surface` has to be readable at all. [This page](https://webaim.org/resources/contrastchecker/) tells you: 7 or more for `text`,
  4.5 or more for `dim`.
- **Light themes** work the same way, the other way around. Look at `paper`.

## Day and night

```
theme = paper
night_theme = yuki
night_wallpaper = stars
night_hours = 19:00-07:00
```

No script, no program in the background. When it's time, the whole desktop changes in one go, the same way a new wallpaper comes.

## Colors from your wallpaper

```
wallpaper = ~/Pictures/mountain.jpg
theme_match = on
```

RuneWM looks for the main color of your picture and turns the whole theme until the accent has it. Dark stays dark and light stays light, so it's as easy to read as before. Another picture, other colors. A black and white one has no main color, so nothing changes.

It also goes the other way round: `wallpaper_colors = theme` paints any picture in the colors of your theme.

Want every single color from the picture? Tools like [matugen](https://github.com/InioX/matugen) and [pywal](https://github.com/eylles/pywal16) can write any file. Put the result in
`~/.config/runewm/themes/wall`, and `theme = wall` changes as soon as the file does.

For pywal, a template in `~/.config/wal/templates/runewm`:

```
background = {background}
surface = {color0}
raised = {color8}
line = {color8}
text = {foreground}
dim = {color7}
accent = {color4}
accent2 = {color5}
alert = {color1}
```

```sh
wal -i ~/Pictures/mountain.jpg && cp ~/.cache/wal/runewm ~/.config/runewm/themes/wall
```

Copy it, don't link it. RuneWM watches the folder `themes`, not the place where a link points to.

## Colors for one app

```
rule = app:kitty accent=#a6e3a1 accent2=#94e2d5
rule = app:chromium theme=paper
```

More in [Window Rules](Window-Rules.md).
