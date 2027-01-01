[RuneWM](../README.md) › [Wiki](README.md) › **Login screen**

# Login screen

RuneWM can also be what you see before you are in. It takes the place of the text console, or of another login screen such as SDDM or greetd.

![The login screen: a clock made of runes, two people, and a field for the password](images/login.webp)

You don't have to use it. RuneWM starts from any login screen, and from a text console too.

## Turning it on

It comes with `sudo make install`, but it only waits there. Nothing changes until you say so:

```sh
sudo runewm-login use
```

There is a switch for it in the settings as well, on the page **Account**. Restart, and it's there.

> **The way back** is `sudo runewm-login leave`. It brings back exactly what you had before. If you can't log in at all, press `Ctrl+Alt+F3`,
> log in on the text console and type it there.

If the login screen crashes five times in a minute, it gives up, and you get the text console. If your own settings are what breaks it, it tries
again without them.

## What you can do there

| Key or click | Does |
| --- | --- |
| type, then Enter | your password. It lands in the field, wherever you clicked last |
| the arrows beside the name, or a small picture | another person |
| the first line below the password | which desktop to start: RuneWM, Hyprland, GNOME, whatever is installed |
| the second line | the power mode: power saver, balanced or performance. It's only there if `power-profiles-daemon` is |
| the buttons | sleep, restart, shut down |

It remembers who came last and which desktop each person used.

Every person can have a desktop open at the same time. **Switch user** in the power menu locks yours and brings the login screen back. If you log in
again, you get your windows back as you left them.

## No black screen

Most login screens go dark for a second or two on the way to the desktop. The monitor switches its resolution or refresh rate, then switches again.

RuneWM looks at how your desktop uses the monitor and writes it down. The next login screen uses the same resolution, refresh rate, scale and
rotation, so there is nothing left to switch. Its last picture stays until the desktop has drawn its first one. If that desktop is RuneWM, they even
share the wallpaper: only the login window turns into runes, and the bar comes in.

The very first time it can't know that yet, so that one may still blink. Logging out into other desktops than RuneWM may blink too, because they clean up in their own way.

## The animation

`welcome` is how the desktop comes in after you logged in, and `farewell` how it leaves. Both know every effect that windows know, your own shaders
included. They are in the settings on the page **Animations**, or in the file:

```
welcome = runes
welcome_from = center
welcome_time = 900
farewell = same
```

`welcome = none` and `farewell = none` turn them off. How the login window itself comes and goes is set with `lock_open` and `lock_close`.

## How it looks

It's the [lock screen](Lock-Screen.md) with more to choose, so everything with `lock_` works here, too. The simplest way:

1. Make your desktop look the way you like.
2. Settings, page **Account**, **Look**: **yours**. In the file that's `login_look = mine`.

That copies your colors, wallpaper, snow, clock and frame. If you change your desktop later, it says **yours, older**, and you can choose **yours** again.

By hand it's the file `/etc/runewm/login.conf`, with the same words as your own settings:

```
theme = sakura
wallpaper = aurora
lock_clock = runes
lock_text = Speak, friend, and enter
lock_open = runes
```

The login screen runs as an account that may do almost nothing. It can't read your home folder, so a picture of yours is copied to `/etc/runewm` when you choose `mine`, and the copy goes when you choose another look.

## Coming in without a password

Settings, page **Account**, **Log in without a password**. Or:

```sh
sudo runewm-login auto YOURNAME
sudo runewm-login auto off
```

It happens once, when the computer starts. After logging out you see the login screen as usual.

> Whoever can press the power button is in then. Your password store stays closed as well, so a browser may ask for its password.

## Who checks the password

[PAM](https://wiki.archlinux.org/title/PAM), with the rules of a text login. Whoever can log in on `Ctrl+Alt+F3` can log in here, and
fingerprints and second factors work if they work there. The rules are in `/etc/pam.d/runewm-login`.

What you see and what checks you are two programs. The screen only asks and passes it on. A service that draws nothing at all decides.

## If something is wrong

```sh
journalctl -b -u runewm-login
runewm-login people
```

The first says what the service did. The second lists the people and desktops it found. A person is missing if their number is below 1000 or their
shell is `nologin`. A desktop is missing if it has no file in `/usr/share/wayland-sessions`.
