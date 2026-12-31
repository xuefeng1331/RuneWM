[RuneWM](../README.md) › [Wiki](README.md) › **Control center**

# Control center

`Super+A`, or its button in the bar. Everything you switch often is in one menu.

![The control center, with tiles in boxes of letters](images/control.webp)

- **A click on a tile** switches it. It stays open, so you can switch the next one.
- **The end of a tile, `›`,** opens more: all networks, all Bluetooth devices, how loud each app is. A right click does the same. `Escape` goes back.
- **With the keyboard:** the arrow keys go around, `Space` or `Enter` switches, `Shift+Enter` opens more.

You only see what your computer has. No Bluetooth, no Bluetooth tile.

## What is in it

```
control_shows = tiles sliders music notifications buttons
control_columns = 2
control_notes = 3
```

Take out what you don't need, or put the music on top. On a small screen it shows fewer notifications, so that everything else still fits.

## Tiles

Turn them on and off on the page **Control center** of the settings. With Runesmith on, you can also put them in your own order:

```
control_tiles = network quiet night awake color wallpaper
```

| Tile | What it does |
| --- | --- |
| `network` | Wi-Fi on and off. With a cable, it shows if it works |
| `bluetooth` | on and off |
| `quiet` | do not disturb |
| `night` | warmer colors. If you have set hours for it, they come back when you turn it on again |
| `awake` | nothing locks and the screen stays on, until you turn it off or log out |
| `mode` | save power, balanced, full speed. Needs `power-profiles-daemon` |
| `saver` | snow and moving wallpapers stand still |
| `snow`, `animations` | on and off |
| `windows` | tiles, or free windows |
| `sound`, `mic` | mute |
| `language`, `ime` | the next keyboard layout, and all input methods |
| `look`, `wallpaper` | the next one |
| `screenshot`, `color`, `clipboard`, `overview` | the same as their shortcuts |
| `screen`, `settings`, `lock`, `power` | the same, too |

The buttons in the last row are made of the same words:

```
control_buttons = settings lock power
```

## Your own tiles 🔨

A name, one letter, and what a key can do:

```
tile = Steam ᛋ run steam
tile = Good_night ᚾ screen off then lock
tile = Fog ᚠ set snow_over toggle
control_tiles = network quiet Steam Good_night Fog
```

- A `_` in the name is a space.
- With `set` and `toggle`, the tile knows if it is on, and shows it.
- Everything from the [list of actions](Keybindings.md) works.

In the settings, **Add a tile** has a few to start with. New ones go to the end of the others.

## How it looks

| `control_style =` | |
| --- | --- |
| `letters` | boxes made of letters. The usual one |
| `filled` | a tile that is on has the accent color |
| `plain` | only the words |

`control_at` puts it in the middle or at an edge of the screen. `control_title` is what stands above it, and `%H:%M` or `Hello, {user}` work there. The colors come from your [theme](Themes-and-Colors.md), the frame from **Menus**.
