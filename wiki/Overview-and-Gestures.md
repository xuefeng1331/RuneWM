[RuneWM](../README.md) › [Wiki](README.md) › **Overview and Gestures**

# Overview and Gestures

## The overview

`Super+O`: all your workspaces at once, small, with everything in them. The windows in there are live.

| To | Do |
| --- | --- |
| go to a workspace | click it, press its number, or use the arrows and `Enter` |
| go to a window | click that window |
| move a window | drag it to another workspace |
| close a window | the middle mouse button |
| leave | `Esc`, `Super+O`, or click on nothing |

`overview_shows = names` writes what's in there instead of showing it. `overview_empty = off` leaves out the empty ones.

There's a button for the bar: put the part `overview` where you like it, see [The Bar](The-Bar.md). And it's a good thing to have in a corner:

```
corner_topleft = overview
```

## Swipes on a touchpad

Three fingers do this from the start:

| Swipe | |
| --- | --- |
| left, right | the next workspace, the previous one. It follows your fingers, and you can change your mind halfway |
| up | the overview |
| down | show the desktop |

Everything else is up to you, with three fingers and with four. A swipe can do whatever a [shortcut](Keybindings.md) can:

```
swipe4_up = apps
swipe4_down = lock
swipe4_left = tiling next
```

Something that can't follow a finger, such as starting a program, happens once your fingers went far enough: `swipe_length` 🔨.

An honest word: this was tested on a made-up touchpad with made-up fingers only, because the PC that RuneWM is made on has no touchpad. If real ones behave strangely, please open an issue.
