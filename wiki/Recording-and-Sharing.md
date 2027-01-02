[RuneWM](../README.md) › [Wiki](README.md) › **Recording and Sharing**

# Recording and Sharing

## OBS

1. Add a source: **Screen Capture (PipeWire)**.
2. RuneWM asks what OBS may see: **The whole screen**, or one of your windows.
3. That's it. A red sign in the bar shows that someone is watching.

Turn on **Remember this** in the question before you pick, and OBS gets the same again next time without asking. To pick something else, open the source in OBS and press **Select**.

A remembered window is that one window. After a restart it's the only one with the same app and the same title. If there is none, or if there are two, RuneWM asks. It never gives an app some other window instead.

A shared window goes on even when it's on another workspace, so you can record a game and look something up meanwhile.

Sound isn't part of it. OBS records that by itself, with **Audio Output Capture**.

## Calls in the browser

Share your screen as usual. Chromium, Firefox and everything made with Electron ask RuneWM, and RuneWM asks you.

**Don't share** is the first line, so nothing happens if the question comes while you're typing and you hit Enter.

## Stopping

Click the red sign. It opens a list of who sees what: the whole screen, or which window. **Stop** ends it for that app, even if the app itself hangs.

Stop means stop: RuneWM forgets everything that app was allowed to see, and it has to ask again. Apps that don't say who they are count as one, so stopping one of them means the others have to ask again, too. If an app ends the sharing by itself, or you close it, what you told RuneWM to remember stays.

What is remembered is in `~/.local/state/runewm/shares`. Delete the file, and everybody has to ask again.

A click on the sign alone never stops anything. It did once, and it cost someone a recording.

While the screen is locked, whoever is watching the screen sees the lock, a shared window stands still, and no app can ask.

## If it doesn't work

- **OBS doesn't have that source.** Install `obs-studio` from your distribution, not a build without PipeWire. Is `pipewire` running? `systemctl --user status pipewire` tells you.
- **Nothing asks.** The portal isn't there. Install `xdg-desktop-portal`, then log out and in again.
- **It shows the wrong desktop.** You started RuneWM next to another desktop and opened OBS on the other one. Start it from inside RuneWM. See [Next to Hyprland](Next-to-Hyprland.md).
- **OBS shows black.** Look at the last lines of `~/.local/state/runewm/log` and [open an issue](https://github.com/xuefeng1331/RuneWM/issues) with them.

## Tools for the terminal

`grim` and other tools that use `wlr-screencopy` work too. They don't ask, because it's you who starts them.
