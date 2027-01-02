<p align="center"><img src="../data/logo.png" width="240" alt="A gold rock made of letters, with the red rune Tiwaz carved into it"></p>

<h1 align="center">RuneWM Wiki</h1>

<p align="center">
  A window manager with letters in its blood. Written in Rust, for Wayland.<br>
  Made by <a href="https://github.com/xuefeng1331">雪風 (@xuefeng1331)</a>
</p>

---

![RuneWM, as it looks at the first start](images/desktop.webp)

RuneWM draws its whole desktop out of text: the wallpaper, the snow, and the runes that your windows are written with when they open. The apps
inside are normal apps. Browsers, games and videos work like anywhere else.

It isn't a fork. The tiling, the bar, the menus, the settings and the notifications are its own, on top of the
[Smithay](https://github.com/Smithay/smithay) library, the same one that niri and COSMIC are built on.

**You don't need this wiki to use it.** Press `Super+comma` and change things until you like them. This wiki is for the day when that isn't enough.

## Start here

| | |
| --- | --- |
| 🧰 **[Installation](Installation.md)** | one line, or building it yourself, trying it first, updating, removing |
| 👣 **[First Steps](First-Steps.md)** | the first ten minutes |
| ⌨️ **[Keybindings](Keybindings.md)** | every shortcut, and how to make your own |
| ❓ **[FAQ](FAQ.md)** | short answers |
| 🛠️ **[Troubleshooting](Troubleshooting.md)** | black screen, no sound, wrong colors: go here |

## The desktop

| Part | What it is |
| --- | --- |
| [Windows and Tiling](Windows-and-Tiling.md) | tiles, floating windows, snapping, dialogs, workspaces |
| [The Bar](The-Bar.md) | where it is, all its parts and menus, your own parts |
| [Dock](Dock.md) | your apps along one side of the screen, with typed icons |
| [Control Center](Control-Center.md) | tiles, sliders, music and notifications in one menu, and your own tiles |
| [Desktop Icons and Widgets](Desktop-Icons-and-Widgets.md) | files on the wallpaper, a clock, a to-do list, the weather, your own widgets, screen corners |
| [The Settings Window](The-Settings-Window.md) | every page, search, descriptions, one Reset button, Runesmith |
| [Lock screen](Lock-Screen.md) | how it looks, when it locks, who checks the password |
| [Login screen](Login-Screen.md) | instead of the text console or another login screen, and how to go back |
| [Screen and Power](Screen-and-Power.md) | resolution, scale, night light, sleep, laptops |
| [Keyboard and Mouse](Keyboard-and-Mouse.md) | layouts, typing Vietnamese or Chinese, touchpad, pointer |
| [Notifications and Screenshots](Notifications-and-Screenshots.md) | the cards, quiet mode, pictures of the screen |
| [Recording and Sharing](Recording-and-Sharing.md) | OBS and video calls |
| [Apps and Games](Apps-and-Games.md) | X11, Steam, Wine, OBS, Flatpak |

## Ricing

| | |
| --- | --- |
| 🎨 **[Ricing Guide](Ricing-Guide.md)** | from the usual look to your own, step by step |
| 🖼️ **[Rices](Rices.md)** | eight whole desktops with pictures, ready to copy |
| [Themes and Colors](Themes-and-Colors.md) | the ten themes, and how to make one |
| [Frames and Titles](Frames-and-Titles.md) | the line around windows, buttons, shadows |
| [Wallpaper and Snow](Wallpaper-and-Snow.md) | pictures turned into letters, your own text art, what falls |
| [Animations](Animations.md) | curves, times, the letters windows are made of |
| [Shaders](Shaders.md) | your own GLSL for windows and for the whole screen |

## Under the hood

| | |
| --- | --- |
| [Settings Reference](Settings-Reference.md) | every key there is, with its values |
| [Configuration Files](Configuration-Files.md) | how the file works, splitting it, words of your own |
| [Window Rules](Window-Rules.md) | different settings for different apps |
| [Modes and Pockets](Modes-and-Pockets.md) | layers of shortcuts, and windows that come when called |
| [Scripting](Scripting.md) | `runewm msg`, JSON, events |
| [Hardware](Hardware.md) | NVIDIA, AMD, Intel, more than one card |
| [Safety](Safety.md) | what RuneWM protects you from, and what it can't |
| [Next to Hyprland](Next-to-Hyprland.md) | running it beside another desktop |
| [Performance](Performance.md) | memory, CPU, and what costs how much |
| [Development](Development.md) | where things are, tests, how to help |
