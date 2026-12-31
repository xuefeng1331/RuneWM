[RuneWM](../README.md) › [Wiki](README.md) › **Recording and Sharing**

# Recording and Sharing

## OBS

1. Add a source: **Screen Capture (PipeWire)**.
2. RuneWM asks what OBS may see: **The whole screen**, or one of your windows.
3. That's it. A red sign in the bar shows that someone is watching.

OBS remembers what you picked. Next time it doesn't ask. To pick something else, open the source and press **Select**.

A shared window goes on even when it's on another workspace, so you can record a game and look something up meanwhile.

Sound isn't part of it. OBS records that by itself, with **Audio Output Capture**.

## Calls in the browser

Share your screen as usual. Chromium, Firefox and everything made with Electron ask RuneWM, and RuneWM asks you.

## Stopping

Click the red sign. It opens a list of who sees what: the whole screen, or which window. **Stop** ends it for that app, even if the app itself hangs.

A click on the sign alone never stops anything. It did once, and it cost someone a recording.

While the screen is locked, whoever is watching the screen sees the lock, a shared window stands still, and no app can ask.

## If it doesn't work

- **OBS doesn't have that source.** Install `obs-studio` from your distribution, not a build without PipeWire. Is `pipewire` running? `systemctl --user status pipewire` tells you.
- **Nothing asks.** The portal isn't there. Install `xdg-desktop-portal`, then log out and in again.
- **It shows the wrong desktop.** You started RuneWM next to another desktop and opened OBS on the other one. Start it from inside RuneWM. See [Next to Hyprland](Next-to-Hyprland.md).
- **OBS shows black.** Look at the last lines of `~/.local/state/runewm/log` and [open an issue](https://github.com/xuefeng1331/RuneWM/issues) with them.

## Tools for the terminal

`grim` and other tools that use `wlr-screencopy` work too. They don't ask, because it's you who starts them.
