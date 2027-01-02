[RuneWM](../README.md) › [Wiki](README.md) › **Performance**

# Performance

Numbers first. They're from one PC (Intel i3-12100F, NVIDIA RTX 3050, 1920x1080), so yours will be a bit different.

## A normal day

Nothing else is open, only the desktop.

| | Processor, in parts of one core | Graphics card | Memory |
| --- | --- | --- | --- |
| how it starts, with snow | 3.8 % | 8 % | 55 MB of its own, 129 MB with shared files |
| without snow | 0.2 % | 0 % | 53 MB of its own, 127 MB with shared files |
| two windows open, nobody touches anything | 0.2 % | 0 % | 58 MB of its own, 132 MB with shared files |

The graphics card was half asleep for this, at a third of its full speed. It also gives RuneWM 35 to 41 MB of its own memory.
X11 apps need Xwayland, and that's another 78 MB.

## What an effect costs

| With | Processor, in parts of one core |
| --- | --- |
| nothing moving | 0.1 % |
| a clock with seconds | 0.2 % |
| `frame_spin = 8` | 1.5 % |
| usual snow (`snow_amount = 80`) | 3.4 % |
| a lot of snow (`snow_amount = 400`) | 12 % |
| three widgets, without snow | 0.1 % |

If nothing changes, nothing is drawn. Really nothing: a desktop that stands still doesn't bother the graphics card at all.

Snow stops when you can't see it, for example behind a full screen window or while the screen is off.

A frame of an animation takes about 1 ms, and 4 ms while the settings move. At 100 Hz there are 10 ms for each. With 100 windows open at once it's 8 ms, but please don't.

## Memory

About **55 MB** of its own. The very first start takes about 105 MB, because the graphics driver translates the shaders. It keeps the result, so from the second start on you
get the small number.

Windows cost what the app behind them costs. RuneWM only keeps pictures of what you can see.

Want to check? `RES` in `htop` shows about 130 MB. It also counts files that other programs share, mostly the graphics driver. This is what RuneWM really adds:

```sh
grep -E 'Private_(Clean|Dirty)' /proc/$(pgrep -x runewm)/smaps_rollup
```

If memory ever runs out, Linux has to end something. RuneWM makes sure that apps go first and the desktop last.

## Making it lighter

From what helps most to what helps least:

```
snow = off
frame_spin = 0
screen_shader =
behind = color
animations = off
```

- **`snow`** costs the most, because it never stops.
- **Wallpapers that move** (`aurora`, `ocean`, `runes`) cost about as much as snow. `wallpaper_moves = off` makes them cost nothing.
- **A `screen_shader` that uses `time`** draws the whole screen about 30 times a second. One without `time` costs next to nothing.
- **`frame_spin`** draws all the time as well, but only a thin line.
- **Animations** cost nothing while nothing moves.
- **Parts of your own in the bar** run a command each time. One that takes long and runs every second is worse than all of the above.

Is something drawing although nothing moves? Turn these off one after another and watch `htop`.

## On battery

`save_power = battery` does the most important part by itself. If you want more, for example no animations at all:

```sh
#!/bin/sh
# ~/bin/battery, with the line:  module = saver 30 ~/bin/battery
if grep -q Discharging /sys/class/power_supply/BAT*/status 2>/dev/null; then want=off; else want=on; fi
[ "$(runewm msg get animations)" = "$want" ] || runewm msg do set animations $want
```

## Games

Full screen games get the screen to themselves: no bar, no snow, no corners. If the graphics driver allows it, the picture of the game goes to the monitor without a copy in between.

What slows games down is nearly always something else. [Apps and Games](Apps-and-Games.md) has a list.
