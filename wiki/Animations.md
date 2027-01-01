[RuneWM](../README.md) › [Wiki](README.md) › **Animations**

# Animations

Page **Animations** in the settings. All of them can be turned off with one switch: `animations = off`.

Animations never make you wait. You can type into a window while it still appears, and a new movement starts from where the old one was.

## What moves how

| Setting | Choices |
| --- | --- |
| `open`, `close` | how windows appear and go |
| `menu_open`, `menu_close` | menus, the settings, the app list |
| `notes_open`, `notes_close` | notifications |
| `dock_open`, `dock_close` | the [dock](Dock.md) |
| `switch` | how workspaces change |
| `wallpaper_change` | how a new wallpaper comes, see [Wallpaper and Snow](Wallpaper-and-Snow.md) |

And these are the ways:

| | |
| --- | --- |
| `runes` | `ᚱᚢᚾᛖᛋ` in the settings. The one RuneWM is named after: written into place letter by letter |
| `unroll` | rolled out like a scroll |
| `glitch` | torn stripes that find together, like a bad TV signal |
| `pop` | grows to its size |
| `slide` | comes in from a side |
| `fade` | just that |
| `own` | your own shader, see [Shaders](Shaders.md) |
| `off` | it's there |

## Where from

Every one of them has a direction. `open_from`, `close_to`, `menu_from`, `notes_from`:

| | |
| --- | --- |
| `auto` | **it depends on where things are.** A window on the left half comes from the left. A menu comes from its button: down from a bar at the top, to the right from a bar on the left |
| `center`, `edges` | from the middle out, or from all sides to the middle |
| `left`, `right`, `top`, `bottom` | from that side |
| `topleft`, `topright`, `bottomleft`, `bottomright` | from that corner |
| `doors`, `curtain` | opens like doors, or like a curtain |
| `pointer` | from where your mouse is |
| `random` | another one each time |

```
open = unroll
open_from = top
close = runes
close_to = pointer
```

## ᚱᚢᚾᛖᛋ

The letters come in a pattern: `runes_pattern` is `wave`, `streaks`, `blinds`, `spiral`, `chess` or `scatter`. `runes_colors = #ff5f9e #ffd75f` gives them colors, `runes_size = 2` makes them big.
Under Runesmith there's more: how long letters stay, how torn the edge is, and how often each letter turns into another one 🔨.

`letters` says which ones it uses:

```
letters = 花桜春風月雪
letters = 01
letters = ♠♥♦♣
```

## Calm

`calm = on` keeps everything where it is and only fades things in and out. For people who get dizzy, and for people who are busy.

## How fast

`speed = 1.5` makes everything half again as fast. Single ones, in milliseconds 🔨:

| Setting | Usual |
| --- | --- |
| `open_time` | 420 |
| `close_time` | 420 |
| `move_time` | 260 |
| `menu_time` | 260 |
| `switch_time` | 420 |

## Curves

A curve says how a movement starts and stops. `soft` slows down at the end, and that's the usual one. Or four numbers, the same as `cubic-bezier` in CSS:

| Write | Feels |
| --- | --- |
| `soft` | calm |
| `0 0 1 1` | steady, like a machine |
| `0.2 0 0 1` | fast, then very gentle |
| `0.3 0 0.2 1` | slow start, slow end |
| `0.34 1.56 0.64 1` | goes a bit too far and swings back |
| `0.68 -0.6 0.32 1.6` | takes a run-up, too |

[cubic-bezier.com](https://cubic-bezier.com) lets you draw one. Copy the four numbers.

The second and fourth number may be below 0 and above 1, and that's what swings. The first and third have to stay between 0 and 1, because time only goes forward.

`curve` is for everything. `open_curve`, `close_curve`, `move_curve` and `switch_curve` 🔨 are for one thing each. Swinging looks good on windows that open and strange on workspaces, so:

```
curve = 0.2 0 0 1
open_curve = 0.34 1.56 0.64 1
```

## A few that go together

**Quiet and quick**

```
open = pop
close = fade
speed = 1.6
curve = 0.2 0 0 1
```

**Everything swings**

```
open = pop
close = pop
curve = 0.34 1.56 0.64 1
```

**An old machine**

```
open = slide
close = off
switch = off
curve = 0 0 1 1
```

**Paper from an old printer**

```
open = unroll
open_from = top
close = unroll
close_to = top
curve = 0 0 1 1
```

**The window broke**

```
open = glitch
close = glitch
open_time = 260
close_time = 300
```

## Single apps

All of this also works for one app in a [window rule](Window-Rules.md): `rule = app:kitty open unroll open_from top`.

## Full screen

Behind a full screen window nothing moves, so games keep the graphics card for themselves.
