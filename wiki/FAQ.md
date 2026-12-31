[RuneWM](../README.md) › [Wiki](README.md) › **FAQ**

# FAQ

### Is it a fork of something?

No. It's written from scratch, with a library called Smithay for the talking to apps and to the kernel. [Development](Development.md) has more.

### Is it a terminal?

No, it only looks like one. The desktop is drawn with letters, and your apps are normal apps: browser, video, games, all of it.

### Can I keep Hyprland?

Yes, and you can even run both at once. See [Next to Hyprland](Next-to-Hyprland.md).

### How do I get out of it?

`Ctrl+Alt+Backspace`. It asks nothing and ends at once, so save your work.

### Does it work with NVIDIA?

It was built on one. See [Hardware](Hardware.md).

### Does it work with AMD and Intel?

It should, and nothing in it is made for one brand. But it hasn't run on a real card of those yet. See [Hardware](Hardware.md).

### Will I have to log in to everything again?

No. All your desktops share one password store. If an early version of RuneWM logged you out somewhere, log in there once more, and it stays. See [Next to Hyprland](Next-to-Hyprland.md).

### I don't like tiles.

`window_mode = free`, and it works like Windows. With `bar = bottom` and the part **Open windows** you even get a taskbar.

### Can I get rid of the icons on the desktop?

Yes, right click the desktop and turn off **Icons**.

### Can I use two monitors?

Not yet. One at a time.

### Can I play games?

Yes. X11 games, Wine and Proton go through Xwayland. Big ones weren't tested one by one, so if yours has a problem, tell us which. See [Apps and Games](Apps-and-Games.md).

### Can I record with OBS?

Yes, with the source **Screen Capture (PipeWire)**. See [Recording and Sharing](Recording-and-Sharing.md).

### Why doesn't the recording show my screen shader?

On purpose. It's for your eyes only, just like the night light. Nobody wants a video that is orange because it was late.

### Where are the settings?

`Super+comma`. The file is `~/.config/runewm/config`. Both are the same thing.

### I see 🔨 in this wiki, but not that setting.

Turn on **Runesmith** at the top of the settings. It shows the ones for people who like to tinker.

### Can I break it with a wrong setting?

No. A wrong line gets a message and is ignored. If the screen stays black after a new resolution, wait 12 seconds, and it goes back by itself.

### Does it send anything anywhere?

No. RuneWM doesn't use the internet at all. The network menu tells NetworkManager which Wi-Fi you want, and that's it. A widget of your own can of course ask the internet for
the weather, because you told it to.

### Can I use Waybar, rofi or dunst?

Rofi and wofi, yes. Waybar works if you turn the own bar off, but it can't show RuneWM's workspaces by itself; [a small script](Scripting.md) can. Notifications are built in, so don't start another program for them.

### Why runes?

Because letters were carved before they were printed. Also, they look good.

### What does ᛏ mean?

That's Tiwaz, the rune of Tyr, who stands for courage. It's the logo, in red on gold rock.
