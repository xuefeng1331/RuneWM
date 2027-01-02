[RuneWM](../README.md) › [Wiki](README.md) › **Frames and Titles**

# Frames and Titles

Everything around a window: the line, the title, the buttons and the shadow. Page **Windows** in the settings. What says 🔨 only shows there while **Runesmith** is on.

## The line

| `frame =` | Looks like |
| --- | --- |
| `round` | a thin line with round corners |
| `square` | the same with corners |
| `double` | two lines |
| `retro` | letters, `╔═╗` and so on, as in an old file manager |
| `own` | your letters |

`border = 2` is how thick the line is (1 to 4), `radius = 14` how round the corners are. The corners of the app inside are cut to match.

### Your own letters

Eight of them, clockwise from the top left corner:

```
top left ─┐ ┌─ top
          ╔═╗ ─ top right
    left ─ ║ ║ ─ right
          ╚═╝ ─ bottom right
bottom left ┘ └─ bottom
```

```
frame = own
frame_text = ╔═╗║╝═╚║
```

Some more:

```
frame_text = ╭─╮│╯─╰│
frame_text = ┏━┓┃┛━┗┃
frame_text = +-+|+-+|
frame_text = ᛭─᛭│᛭─᛭│
frame_text = ◜─◝│◞─◟│
```

Every letter has to be as wide as a normal one, so no Chinese and no emoji here.

## Colors

```
frame_colors = #ff9ec4 #9fd8ff 45deg
frame_colors_inactive = #44444480
```

The second one, for windows without the focus, is 🔨.

One to four colors, and an angle if you like. `0deg` goes from left to right, `90deg` from top to bottom. Eight digits instead of six make a color see-through: `80` at the end is half, `00` is nothing.

`frame_spin = 8` lets the colors travel around the window in eight seconds. The settings call it *Runelight*.

## Title and buttons

```
title = left
title_text = « {app} ᛫ {title} »
buttons = text
button_text = [_] [+] [x]
buttons_side = left
```

- `title` is `left`, `center` or `off`.
- Web pages like to put whole sentences in there. RuneWM keeps the page, the site and the browser: `xuefeng1331/RuneWM GitHub - Chromium`. `title_short = off` shows all of it.
- In `title_text` 🔨, `{title}`, `{app}` and `{ws}` (the workspace) are filled in.
- `buttons` are `icons`, `dots`, `text` or `off`. Only free windows have them (`window_mode = free`). Tiles have none: `Super+Q` closes, and a right click on the title opens a menu with the rest.
- `button_text` is for `text`: three words for hide, make big, and close.
- `buttons_shown = close` leaves out the other two. The order is yours as well: `close minimize maximize`. The keys for them work anyway.
- `buttons_when` is `always`, `active` (only on the window you're in) or `pointer` (only while the mouse is on the title).
- `title_colors = #ff9ec4 #1b1016` is what's behind the name, and then the name itself.

And for those who want it exactly 🔨:

| Setting | |
| --- | --- |
| `title_colors_inactive` | the same for the other windows |
| `title_bold` | thick letters: `active`, `always` or `never` |
| `title_most = 40` | cuts the title after 40 letters |
| `buttons_width = 40` | how much room a button has. More is easier to hit |
| `buttons_colors = #febc2e #28c840 #ff5f57` | for hide, make big and close |

With `title = off` you move windows with `Super` + left mouse button.

## Shadow

```
shadow = 40
shadow_strength = 45
shadow_color = #000000
```

`shadow` is how far it reaches, in pixels. A bright color and a strength of 70 make it a glow.
`shadow_right` and `shadow_down` 🔨 let it fall to one side, as if there was a lamp: `shadow_down = 40` is the one from old posters. `shadow_of` 🔨 is `all`, `active` or `floating`.
 Tiles that touch each other (`gaps = 0`) have no room for a shadow, so take `0` there.

## Menus have a frame, too

Menus, notifications and widgets wear the same frame as your windows. Give them their own:

```
menu_frame = double
menu_frame = round
menu_radius = 20
```

`same` is as around windows. 🔨 `menu_border` is how thick it is and `menu_frame_colors` its colors, written like `frame_colors`.

## Gaps

`gaps` between windows, `gaps_out` between them and the edge of the screen.

## See-through windows

```
opacity = 90
opacity_inactive = 80
behind = clear
```

| `behind =` 🔨 | What you see through a window |
| --- | --- |
| `clear` | everything behind it, sharp |
| `color` | only the background color. This costs nothing |

There is no blur. This desktop is made of letters, and letters want to be read.

`darken = 20` makes all windows darker except the active one. It's a good way to see where you are without any line at all.

## All of that for one app

```
rule = app:kitty frame=double border=3 title=off
rule = app:firefox opacity 100 shadow=0
```

See [Window Rules](Window-Rules.md).
