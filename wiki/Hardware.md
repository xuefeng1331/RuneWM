[RuneWM](../README.md) › [Wiki](README.md) › **Hardware**

# Hardware

## Graphics cards

| Card | Driver | How well is it tested? |
| --- | --- | --- |
| NVIDIA | NVIDIA's own (`nvidia-open` or `nvidia`) | every day, on an RTX 3050 |
| AMD | Mesa (`amdgpu`) | the driver yes, a real card no |
| Intel | Mesa (`i915`, `xe`) | the driver yes, a real card no |
| a virtual PC | Mesa (`virtio`) | with every big change |

It needs OpenGL ES 2, which every card of the last fifteen years or so has. Nothing in RuneWM asks which brand you have. It asks the driver what it can do and works with that.

"A real card no" is meant honestly: RuneWM ran on Mesa without a card and in a virtual PC, because there was no AMD or Intel card around. If you have one and it works, or doesn't,
[please say so](https://github.com/xuefeng1331/RuneWM/issues).

### NVIDIA

The driver has to be allowed to set the screen mode. On Arch that's the default by now. Check it:

```sh
cat /sys/module/nvidia_drm/parameters/modeset
```

`Y` is right. If it says `N`, add `nvidia_drm.modeset=1` to your kernel line. **Read how your own boot loader does that first**, and keep a USB stick with a live system around. Always a good idea.

### AMD and Intel

Nothing to do. `mesa` is all you need.

### More than one card

RuneWM takes the card your monitor is plugged into. If there are monitors on several, it takes the one the PC started with. You can pick another:

```sh
ls -l /dev/dri/by-path/
RUNEWM_CARD=/dev/dri/card1 runewm
```

The number can change after a restart, the names in `by-path` don't. So for a line that you want to keep, use one of those.

On a laptop with two cards, RuneWM draws everything with the one the screen is connected to. A game can still use the other one:

```sh
prime-run steam                    # NVIDIA is the other one
DRI_PRIME=1 steam                  # AMD is the other one
```

What did it take? The log knows:

```sh
grep using ~/.local/state/runewm/log
```

## Processors

Any 64-bit one from Intel or AMD. There's no code for one brand. Two old cores are enough for the desktop itself; your browser wants more than RuneWM does.

## Memory

See [Performance](Performance.md). It's not much.

## Monitors

- **One at a time**, for now. If you plug in a second one, it stays dark.
- Resolution, refresh rate, scale and rotation: [Screen and Power](Screen-and-Power.md).
- You can pull the cable out and plug it back in. Your windows are still there.
- No variable refresh rate (G-Sync, FreeSync) and no HDR yet.

## Laptops

- Brightness keys change the lamp of the screen. If the screen has none that Linux knows, RuneWM makes the picture darker instead.
- Put `battery` into the bar if it isn't there. You get a warning before it's empty.
- Closing the lid: see [Screen and Power](Screen-and-Power.md#laptops).
- Touchpads: tap to click, natural scrolling and so on are in [Keyboard and Mouse](Keyboard-and-Mouse.md).

These were tested with a made-up battery, lid, lamp and touchpad in a virtual PC, not on a real laptop.

## Mice, keyboards and the rest

Whatever works with `libinput` works here, and that's nearly everything. Touchscreens and drawing tablets don't work yet.
