# Lock screen

`Super+L` locks. Type your password, press Enter, and you're back.

![The lock screen: a big clock, your picture, and a password made of runes](images/lock.webp)

The runes in the password field are random. They say nothing about what you type, not even that two letters are the same.

## The basics

They are in the settings, on the page **Lock screen**.

| Setting | Does |
| --- | --- |
| `lock_after = 10` | locks by itself after ten minutes without a key or the mouse. Films don't count |
| `lock_grace = 5` | if it locked by itself, the first five seconds need no password. For everybody who sits right there and just reads |
| `lock_off = 1` | turns the screen off after one minute while it's locked, whatever `screen_off` says |
| `lock_sleep = on` | locks before the PC goes to sleep, and sleep waits until the lock is there |

`loginctl lock-session` works, too. So do the lock buttons of other programs.

## The keys

| Key | Does |
| --- | --- |
| Enter | tries the password. You can type the next one while the last one is still being checked |
| Escape, Ctrl+U | throws away what you typed |
| Ctrl+Backspace | the same |
| Tab, Shift+Tab | go to the buttons below and back. Typing always lands in the password |

Volume keys and the keys of a music player still work. Your own shortcuts don't, unless you write `locked` in front of them. See [Keybindings](Keybindings.md).
**Restart** and **Shut down** want a second click, because your windows are still open behind the lock.

## Make it yours

```
lock_wallpaper = aurora
lock_dim = 50
lock_mask = ᚠᚢᚦᚨᚱᚲ
lock_text = On for {up}
lock_clock = runes
lock_clock_size = 3
```

- **Wallpaper:** `same` is the one you have, with everything that moves in it. Any other drawing of RuneWM works, too, and so does a picture file. Then it stands still.
- **Letters:** `lock_mask` can be `runes`, one letter such as `•`, a few letters that take turns, or `nothing`. With `nothing`, nobody can count along.
- **You:** `lock_face` shows your picture from `~/.face`, the rune of your name, or nobody.
- **Places:** `lock_place` and `lock_clock_place` take a corner, a side, or numbers. `lock_clock_place = 50 14` means in the middle, and 14 percent from the top.
- **Coming and going:** `lock_open`, `lock_close` and `lock_from` know every effect that windows know, your own shaders included.

One minute after the last key, snow and moving wallpapers stand still on the lock screen. Nobody is looking, and it saves power.

The frame is the same as around menus. Every setting is in the [reference](Settings-Reference.md#lock-screen).

## Who checks the password

PAM does, the part of Linux that also checks it when you log in. So your fingerprint reader, your security key or a second question work here if they work there.
The check happens in a little program of its own. If that one crashes, the screen stays locked.

If RuneWM itself crashes while it's locked, you're back at the login screen. If you started it by hand from a text console, that console is logged out, so nobody finds your shell open.

`make install` puts the rules into `/etc/pam.d/runewm`. If they're missing, RuneWM uses the ones of `hyprlock`, `swaylock` or `login`. If there are none at all, it says so and doesn't lock,
because a lock that nobody can open is no fun.

> Three wrong passwords in a row block your account for ten minutes on many systems. That's PAM again, and the lock screen shows you what it says.

The window that asks for your password when a program needs more rights is described in [Apps and Games](Apps-and-Games.md#passwords).

## I like my old one

Any program that speaks `ext-session-lock-v1` works, such as `hyprlock` or `swaylock`:

```
lock = swaylock -f -c 0b0e14
```

If such a program crashes, the screen **stays** locked and empty. That's on purpose: a crash must not let anybody in. To get out of that, press `Ctrl+Alt+F3`, log in and start it again
on RuneWM's screen: `ls $XDG_RUNTIME_DIR/runewm-*.sock` shows its name, and then it's `WAYLAND_DISPLAY=wayland-1 hyprlock`.
