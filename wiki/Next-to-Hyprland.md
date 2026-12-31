[RuneWM](../README.md) › [Wiki](README.md) › **Next to Hyprland**

# Next to Hyprland

Can you have RuneWM and Hyprland (or KDE, GNOME, Sway) on the same PC? **Yes.** They don't share any files, and RuneWM never writes to the settings of another desktop.

Even at the same time works. Here's what happens then.

## The three ways to run it

| How | What it is |
| --- | --- |
| Pick RuneWM on the login screen | the usual way. It's the only desktop |
| `Ctrl+Alt+F3`, log in, `runewm` | the real thing, while the other desktop waits on its own console. `Ctrl+Alt+F1` or `F2` goes back |
| `runewm` in a terminal | a window inside your desktop. Good for a look, and for trying a rice |

Which one it is, it finds out by itself.

## In a window

`Super` belongs to the desktop around it, so **`Alt` does what `Super` does** in there. Everything else is the same, except for what only a real screen has: resolution, brightness, turning it off.

## Next to another desktop

Two desktops of the same user want the same things: one place for notifications, one for passwords, one that answers when OBS asks for the screen. The one that was there first has them.

So if RuneWM sees that another desktop is running, its apps get a **message bus of their own**. That means:

- Notifications of apps in RuneWM show up in RuneWM. Those of the other desktop stay over there.
- OBS in RuneWM records RuneWM, and OBS in Hyprland records Hyprland.
- **You stay logged in.** The password store (KWallet, GNOME Keyring) is the one thing both desktops share. Browsers lock their logins with a key from there, so
  if they found another store, they'd throw you out everywhere. RuneWM hands them the real one.
- Fcitx runs once for each desktop.
- Some apps only want to run once. Firefox, for one, opens a new window on the *other* desktop, or says that it's already running. Close it over there first.
- Flatpak apps can't open files through a file dialog in RuneWM while the other desktop is running. There can only be one helper for that per user.

If RuneWM is the only desktop, none of this counts.

## One after the other

Log out of one, log in to the other. Nothing special.

When RuneWM ends, it takes back everything it told the system. If another desktop has started in the meantime, it leaves that one's things alone.

## Going back to Hyprland for good

```sh
sudo make uninstall
rm -r ~/.config/runewm ~/.local/state/runewm
```

The first line in the folder you built it in. That's all there ever was.

## Coming from Hyprland

| Hyprland | RuneWM |
| --- | --- |
| `hyprctl dispatch` | `runewm msg do` |
| `hyprctl clients -j` | `runewm msg json` |
| `hyprctl keyword` | `runewm msg do set` |
| `.socket2.sock` | `runewm msg events` |
| `exec-once` | `start` |
| `windowrule` | [rule](Window-Rules.md) |
| `submap` | [modes](Modes-and-Pockets.md) |
| special workspace | [pockets](Modes-and-Pockets.md) |
| `source` | `include` |
| `$variable` | `$word` |
| `bezier` | `curve` |
| `decoration:screen_shader` | `screen_shader`, but [written a bit differently](Shaders.md) |
| Waybar | it's built in: [The Bar](The-Bar.md) |
| dunst, mako | built in |
| wofi, rofi | built in |
| hyprpaper | built in |
| hyprlock | the same one works |
| plugins | none |
| several monitors | not yet |
