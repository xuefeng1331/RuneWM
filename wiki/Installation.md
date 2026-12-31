[RuneWM](../README.md) › [Wiki](README.md) › **Installation**

# Installation

RuneWM is built and tested on **CachyOS** with an **NVIDIA** card. Arch and everything based on it should be the same. Other distributions work
if they have the libraries below, but nobody has written a package for them yet.

There is no ready-made download. You build it yourself, and `make` does all of it.

## What you need

### To build it

| Arch package | Why |
| --- | --- |
| `rust` | the compiler. Take the newest you can get; it's built with 1.100 here |
| `clang`, `pkgconf`, `make` | to find and connect the C libraries |
| `mesa`, `libinput`, `seatd`, `libxkbcommon`, `pipewire` | graphics, mouse and keyboard, the right to use them, layouts, screen sharing |

### To run it

| Arch package | Without it |
| --- | --- |
| `xorg-xwayland` | no X11 apps, and that includes most games and Wine |
| `ttf-jetbrains-mono-nerd` | another font is used, and some icons are missing |
| `noto-fonts-cjk` | Chinese, Japanese and Korean letters are empty boxes |
| `xdg-desktop-portal-gtk` | no file dialogs in some apps |

### Nice to have

Everything here turns on one thing. If it's missing, only that thing doesn't work.

| Arch package | What for |
| --- | --- |
| `kitty`, `chromium`, `dolphin` | the usual terminal, browser and file manager. [Pick others](The-Settings-Window.md) if you like |
| `grim`, `slurp`, `wl-clipboard`, `libnotify`, `xdg-user-dirs` | screenshots |
| `wireplumber` | the volume in the bar and on the keyboard |
| `playerctl` | the play and pause keys |
| `accountsservice` | your name and picture, on the page **Account** and the login screen |
| `power-profiles-daemon` | power saver, balanced and performance |
| `imagemagick` | your own pictures as wallpaper |
| `librsvg` | SVG pictures and icons. Most desktops have it already |
| `polkit-kde-agent` | windows that ask for your password |
| `fcitx5` | typing Vietnamese, Chinese, Japanese and more |

All at once:

```sh
sudo pacman -S --needed rust clang pkgconf make mesa libinput seatd libxkbcommon pipewire xorg-xwayland \
    ttf-jetbrains-mono-nerd noto-fonts-cjk xdg-desktop-portal-gtk \
    grim slurp wl-clipboard libnotify xdg-user-dirs wireplumber playerctl accountsservice power-profiles-daemon imagemagick librsvg polkit-kde-agent
```

## Building

```sh
git clone https://github.com/xuefeng1331/RuneWM
cd RuneWM
make
```

The finished program is `target/release/runewm`. It's one file and it doesn't need the folder around it.

## Trying it first

You don't have to install anything to have a look.

**In a window.** Run `target/release/runewm` in a terminal of the desktop you use now. RuneWM opens as a window. The `Super` key belongs to the
desktop around it, so in there every shortcut uses `Alt` instead.

**For real.** Your other desktop can stay open.

1. Press `Ctrl+Alt+F3`. You see a black screen that asks for your name and password. Log in.
2. Run `~/RuneWM/target/release/runewm` (or wherever you put it).
3. `Ctrl+Alt+Backspace` leaves RuneWM. `Ctrl+Alt+F1` goes back to your other desktop. On some systems that is `F2` or `F7`.

> **Tip:** write that last line down before you start. Everybody forgets it at the worst moment.

[Next to Hyprland](Next-to-Hyprland.md) explains what happens to your other desktop meanwhile. In short: nothing.

## Installing

```sh
sudo make install
```

Log out, and pick **RuneWM** on the login screen. This is what it puts on your system:

| File | What it's for |
| --- | --- |
| `/usr/bin/runewm` | the program |
| `/usr/share/wayland-sessions/runewm.desktop` | the entry on the login screen |
| `/usr/share/xdg-desktop-portal/portals/runewm.portal`, `…/runewm-portals.conf` | tell apps who to ask for screen sharing |
| `/usr/share/icons/hicolor/512x512/apps/runewm.png` | the icon |
| `/etc/pam.d/runewm`, `/etc/pam.d/runewm-login*` | who may unlock and log in |
| `/usr/bin/runewm-login`, `/usr/lib/systemd/system/runewm-login.service`, `/usr/lib/sysusers.d/runewm-login.conf` | the [login screen](Login-Screen.md). It waits until you turn it on |
| `/usr/share/polkit-1/actions/org.runewm.login.policy` | so the settings may ask for your password to change it |
| `/usr/share/runewm/logo.txt`, `logo.ansi` | the rock with the rune, for your terminal |
| `/usr/share/licenses/runewm/LICENSE` | the license |

Another place: `sudo make install PREFIX=/usr/local`. People who make packages want `DESTDIR` too:

```sh
make DESTDIR="$pkgdir" install
```

## Updating

```sh
cd RuneWM
git pull
make
sudo make install
```

Then log out and in again. Your settings stay. If a setting has a new name one day, a message on the screen tells you which line it is, and the
rest of the file still counts.

## Removing

```sh
sudo make uninstall
```

If you use RuneWM's login screen, do `sudo runewm-login leave` first. It reminds you, too.

That leaves your own files alone. If you want them gone too:

| Folder | What's in it |
| --- | --- |
| `~/.config/runewm/` | your settings and themes |
| `~/.local/state/runewm/` | the log |

## Next

[First Steps](First-Steps.md).
