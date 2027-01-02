[RuneWM](../README.md) › [Wiki](README.md) › **Troubleshooting**

# Troubleshooting

First of all, the log. It says what went wrong most of the time:

```sh
less ~/.local/state/runewm/log        # since the last start
less ~/.local/state/runewm/log.old    # the time before, so after a crash it's this one
```

## The way out

From gentle to not so gentle:

1. `Ctrl+Alt+Backspace` ends RuneWM.
2. `Ctrl+Alt+F3` opens a console. Log in there, then `pkill runewm`.
3. `pkill -9 runewm`, in the same place.

## It doesn't start

### "can't take over the screen, is this a text console"

You started it over SSH, or in `tmux` from another session. Press `Ctrl+Alt+F3`, log in, and start it there.

### "there is no graphics card"

The kernel driver isn't loaded. `ls /dev/dri` should show a `card` something. On NVIDIA, see [Hardware](Hardware.md).

### "the graphics card isn't ready", many times

Another program holds the card. RuneWM asks again for two seconds, which is enough for a login screen that is just closing. If it still doesn't work, are you still logged in graphically on the same console?

### It opens in a window instead of on the screen

You started it from a terminal in another desktop. That's what it does there. See [Next to Hyprland](Next-to-Hyprland.md).

### It isn't on the login screen

`sudo make install` puts it there. Some login screens need to be started again to see it.

## Black screen

- The log says `using /dev/dri/card…`. Is your monitor plugged into that one? If not, try another with `RUNEWM_CARD`. See [Hardware](Hardware.md).
- Did you change the resolution? Wait 12 seconds.
- A shader of your own that paints everything black is a classic. Take `screen_shader` out of the config, from a console:

```sh
sed -i 's/^screen_shader/# screen_shader/' ~/.config/runewm/config
```

## Looks

### Empty boxes instead of icons

`sudo pacman -S ttf-jetbrains-mono-nerd`, then start RuneWM again.

### Empty boxes instead of Chinese or Japanese

`noto-fonts-cjk`.

### Everything is tiny, or huge

`scale`, on the page **Screen** in the settings.

### X11 apps are blurry with a scale of 1.5

X11 knows nothing about scales, so they're enlarged like a photo. Most apps have a Wayland mode: `env = ELECTRON_OZONE_PLATFORM_HINT=auto` helps for many of them.

### My wallpaper doesn't show

Is `imagemagick` installed? Does `magick identify yourfile` know the picture?

### My setting does nothing

Is it in the file twice, or in an `include` that comes later? The last one wins. Ask what RuneWM thinks: `runewm msg get gaps`.

## Keyboard and mouse

### A shortcut does nothing

Another one may have the same keys; the last one wins. `runewm msg get bind` lists all of them.

### All shortcuts stopped working

Is there a word in the bar that you don't know? You're in a [mode](Modes-and-Pockets.md). `Esc` gets you out.

### Wrong layout

`layout` on the page **Keyboard**.

### I can't type Vietnamese, Chinese or Japanese

`fcitx5` has to be running. If you have `start` lines of your own, they replace the usual ones, so add `start = fcitx5 -d`.

### Garbage on the screen after sleep

`Super+Ctrl+Shift+B` starts the graphics again. Your windows stay, and it takes a blink. RuneWM does the same by itself when the driver says that the card was reset or has lost its
memory. Some drivers keep that to themselves, so you have a key for it. If you know it from Windows: yes, it's the same one.

## Apps

### An app opens on the wrong desktop

It's already running over there. See [Next to Hyprland](Next-to-Hyprland.md).

### An app asks me to log in again

It shouldn't. Early versions of RuneWM did this when another desktop was running, but every desktop uses the same password store now.

If an old version made you log in over there, you may have to do it **one last time**. After that it stays.

Still not right? Is your password store running? `busctl --user list | grep -iE 'secrets|kwallet'` should show at least one line. If it does, please
[open an issue](https://github.com/xuefeng1331/RuneWM/issues).

### No window asks for my password

RuneWM does that itself, as long as `polkit` is installed and `ask` is `own`, which is the usual. Another program may have been faster: only one can do it.
`~/.local/state/runewm/log` says so then. With `ask = other` you need a program for it, such as `polkit-kde-agent`.

### A game grabs the mouse, or doesn't

[Apps and Games](Apps-and-Games.md).

### A window is stuck

`Super+Q` asks it nicely. If it doesn't answer, RuneWM asks you ten seconds later whether to force it. `Super+Shift+Q` forces it right away.

## Sharing the screen

### OBS shows black, or no source

Take **Screen Capture (PipeWire)**, not *X11* or *Display Capture*. Then see [Recording and Sharing](Recording-and-Sharing.md).

### Discord or the browser only offers X11 windows

It runs as an X11 app. Start it in Wayland mode, or use the browser version.

## It crashed

Sorry. Please [tell us](https://github.com/xuefeng1331/RuneWM/issues), with `log.old` and what you did last. These two help a lot, if you have them:

```sh
coredumpctl list runewm
coredumpctl info runewm | head -60
```

Look through it before you post it. It can contain names of files and programs. Since 1.6.0, what a program was started with stays out of it.
