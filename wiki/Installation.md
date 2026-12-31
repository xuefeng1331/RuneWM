[RuneWM](../README.md) › [Wiki](README.md) › **Installation**

# Installation

On Arch Linux, CachyOS, EndeavourOS and the rest of that family, it's one line:

```sh
curl -fsSL https://raw.githubusercontent.com/xuefeng1331/RuneWM/main/install.sh | bash
```

![The installer: a gold rock with a red rune, and what it found out about the computer](images/installer.webp)

It looks at your computer, lets you choose, and shows you the whole plan. **Until you agree, it changes nothing.** Then you restart, and that's it.

RuneWM is built and tested on CachyOS with an NVIDIA card. For other families of Linux nobody has written a package yet, but you can
[build it yourself](#building-it-yourself).

## What the installer does

| Page | What you choose |
| --- | --- |
| Welcome | nothing. It shows your system, your graphics card and how you log in now |
| What do you want to have? | sound, screenshots, file dialogs, a terminal, a browser and so on. What you have already isn't touched |
| How do you want to log in? | keep what you have, or RuneWM's own [login screen](Login-Screen.md) |
| This is going to happen | every package by name, and one last chance to go back |

Then it does three things:

1. It gets the newest RuneWM from the [releases](https://github.com/xuefeng1331/RuneWM/releases) and checks that the download is complete.
2. `pacman` installs it, together with the packages you chose. If your list of packages is too old for that, the whole system is updated first, as Arch wants it.
3. If you chose the login screen, it's turned on for the next start.

It never touches your files, your other desktops, or the options of your kernel. What it did is written down in `~/.local/state/runewm/install.log`.

Read it before you run it, if you like. That's a good habit with everything that ends in `| bash`:

```sh
curl -fsSLO https://raw.githubusercontent.com/xuefeng1331/RuneWM/main/install.sh
less install.sh
bash install.sh
```

`bash install.sh --yes` asks nothing, takes the usual parts and leaves your login alone.

### All the parts

RuneWM itself needs `libinput`, `mesa`, `seatd`, `libxkbcommon`, `libpipewire`, `pam`, `polkit`, `xorg-xwayland` for older apps, and the fonts
`ttf-jetbrains-mono-nerd` and `ttf-dejavu`. They come along by themselves. It brings its own runes.

Everything here turns on one thing. If it's missing, only that thing doesn't work.

| Arch package | What for |
| --- | --- |
| `noto-fonts-cjk` | Chinese, Japanese and Korean letters. Without it they are empty |
| `wireplumber`, `pipewire-pulse` | sound, and the volume in the bar |
| `playerctl` | the play and pause keys |
| `grim`, `slurp`, `wl-clipboard`, `libnotify`, `xdg-user-dirs` | screenshots |
| `xdg-desktop-portal`, `xdg-desktop-portal-gtk` | file dialogs in some apps, and sharing the screen |
| `imagemagick`, `librsvg` | your own pictures as wallpaper, SVG icons |
| `power-profiles-daemon` | power saver, balanced and performance |
| `accountsservice` | your name and picture, on the page **Account** and the login screen |
| `kitty`, `chromium`, `dolphin` | the usual terminal, browser and file manager. [Pick others](The-Settings-Window.md) if you like |
| `polkit-kde-agent` | windows that ask for your password |
| `fcitx5` with `fcitx5-unikey`, `fcitx5-chinese-addons` or `fcitx5-mozc` | typing Vietnamese, Chinese or Japanese |

## Building it yourself

```sh
sudo pacman -S --needed rust clang pkgconf make git mesa libinput seatd libxkbcommon pipewire xorg-xwayland ttf-jetbrains-mono-nerd ttf-dejavu
git clone https://github.com/xuefeng1331/RuneWM
cd RuneWM
make
```

The finished program is `target/release/runewm`. It's one file and it doesn't need the folder around it. On other systems the packages have other
names, and the compiler has to be new: it's built with Rust 1.100 here.

`sudo make install` puts it on your system. If you'd rather have a package that `pacman` knows, use the recipe instead:

```sh
cd data/arch
makepkg -si
```

Don't do both, or the package manager finds files that aren't its own. `sudo make uninstall` takes the first one away.

## Trying it first

You don't have to install anything to have a look. Build it as above, and leave out the last step.

**In a window.** Run `target/release/runewm` in a terminal of the desktop you use now. RuneWM opens as a window. The `Super` key belongs to the
desktop around it, so in there every shortcut uses `Alt` instead.

**For real.** Your other desktop can stay open.

1. Press `Ctrl+Alt+F3`. You see a black screen that asks for your name and password. Log in.
2. Run `~/RuneWM/target/release/runewm` (or wherever you put it).
3. `Ctrl+Alt+Backspace` leaves RuneWM. `Ctrl+Alt+F1` goes back to your other desktop. On some systems that is `F2` or `F7`.

> **Tip:** write that last line down before you start. Everybody forgets it at the worst moment.

[Next to Hyprland](Next-to-Hyprland.md) explains what happens to your other desktop meanwhile. In short: nothing.

## What ends up on your system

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

Run the installer again. If you built it yourself:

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
sudo pacman -R runewm
```

If you use RuneWM's login screen, the one from before comes back by itself.

If you built it yourself, it's `sudo runewm-login leave`, then `sudo make uninstall`.

That leaves your own files alone. If you want them gone too:

| Folder | What's in it |
| --- | --- |
| `~/.config/runewm/` | your settings and themes |
| `~/.local/state/runewm/` | the log |

## Next

[First Steps](First-Steps.md).
