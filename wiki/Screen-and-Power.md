[RuneWM](../README.md) › [Wiki](README.md) › **Screen and Power**

# Screen and Power

Page **Screen** in the settings.

## Resolution and refresh rate

The list has every size your monitor offers, with its real numbers, such as `1920x1080` or `2560x1440`. The one that the monitor itself prefers says **(best)** behind it. Refresh rates are the ones your monitor can do at that size.

```
resolution = 2560x1440
refresh = 144
```

`best` in both is what you have if you never touch it.

After a change you're asked if you want to keep it. No answer in 12 seconds is a no.

## Size of everything

`scale = 1.25` makes everything a quarter bigger. From 0.5 to 4. Apps that know about scales stay sharp. X11 apps don't, so those are enlarged like a photo.

## Rotation

`rotate = 90`, `180` or `270`, clockwise. For monitors that stand on their side.

## Brightness

On a laptop this is the real lamp of the screen. On a normal monitor RuneWM can't reach the lamp, so it makes the picture darker instead.
`100` is as bright as it gets. The brightness keys of your keyboard change it in steps of 5.

## Magnifier and color picker

Both are on the page **Screen**, and both are explained in [Keyboard and Mouse](Keyboard-and-Mouse.md).

## Night light

Less blue in the evening.

```
night = on
night = 20:00-07:00
warmth = 4000
```

`on` is always, two times are from then to then. `warmth` is a color temperature: 6500 changes nothing, 4000 is warm, 2700 is an old light bulb.

Screenshots and recordings don't get the warm colors. Only your eyes do.

## When you're away

| Setting | Does |
| --- | --- |
| `lock_after = 10` | locks after ten minutes without a key or the mouse |
| `screen_off = 15` | turns the screen off. Any key brings it back |
| `suspend_after = 30` | puts the PC to sleep |

`0` means never, and never is the usual. While a video plays, nothing of this happens, as long as the player tells the desktop about it. All common ones do.

> **Going to sleep doesn't lock by itself.** If you want a locked screen after waking up, make `lock_after` shorter than `suspend_after`.

## Save power

`save_power = battery` lets everything stand still that would move forever: snow, moving wallpapers, the light on frames, shaders that use the time. Plug the laptop in and it snows again.
`always` does it all the time, and `never` is the usual.

## Locking

`Super+L` starts your lock program. The usual one is `hyprlock`, and any other that speaks `ext-session-lock-v1` works, such as `swaylock`:

```
lock = swaylock -f -c 0b0e14
```

While it's locked, nothing but the lock is drawn and nothing else gets your keys. If the lock program crashes, the screen **stays** locked and empty. That's on purpose:
a crash must not let anybody in. To get out of that, press `Ctrl+Alt+F3`, log in and start the
locker again on RuneWM's screen: `ls $XDG_RUNTIME_DIR/runewm-*.sock` shows its name, and then it's `WAYLAND_DISPLAY=wayland-1 hyprlock`.

## Laptops

- The bar shows the battery if there is one, and RuneWM warns you before it's empty.
- Touchpad settings are on the page **Mouse**.
- What happens when you close the lid is up to systemd. It sleeps, usually. `/etc/systemd/logind.conf` has `HandleLidSwitch`.

To be honest: the laptop parts were tested with made-up batteries and lamps, not on a real laptop. [Tell me](https://github.com/xuefeng1331/RuneWM/issues) how it goes.

## More than one monitor

Not yet. RuneWM uses one, the first one it finds that's plugged in. If you pull the plug and put it in another monitor, it moves there and your windows come along.
