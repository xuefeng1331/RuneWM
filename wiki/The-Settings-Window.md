[RuneWM](../README.md) › [Wiki](README.md) › **The Settings Window**

# The Settings Window

`Super+comma`, or the gear in the bar. Everything you change shows right away and is saved right away. There is no "Apply" button to forget.

![The settings window, with a description under each setting](images/settings.webp)

## With the keyboard

| Press | To |
| --- | --- |
| `↑` `↓` | go through the lines |
| `←` `→` | change the value |
| `Enter` or `Space` | open the list, or turn a switch |
| just type | search everything: settings, groups, lists, even your shortcuts. The order of the words doesn't matter |
| `Delete` | go back to the usual value |
| `Tab`, `Shift+Tab` | next page, previous page |
| `Esc` | close an open list, or the settings |

It is a window like any other. Drag it at the top, or with `Super` + left mouse button anywhere. Leave it open while you work. If you go to another workspace, it stays on the one where you opened it, and `Super+Shift+3` takes it along to the third. Only its size is fixed.

With the mouse, click what you want to change. A click beside an open list closes the list, a click beside a field ends the typing. Sliders can be pulled.

## Typing in a field

A field works the way you'd expect: click between two letters and type there. The search, the app menu and the other menus can do the same.

| | |
| --- | --- |
| click | the cursor goes there |
| pull, or `Shift` with the arrows, `Home` and `End` | mark something |
| double click, triple click | mark a word, or all of it. `Ctrl+A` marks all, too |
| `Ctrl+C` `Ctrl+X` `Ctrl+V` | copy, cut and paste, also from and to your apps |
| `Ctrl+←` `Ctrl+→` | go word by word |
| `Ctrl+Backspace` | delete a word |
| `Ctrl+U` | empty the field |
| `Enter`, `Esc` | keep it, or forget it |

Your input method works in here, too. Switch to Telex, pinyin or whatever you have in Fcitx, and type. The word you're at is underlined, and the suggestions show up right below it: click one, or press its number. Passwords are the exception: nobody listens to those.

Numbers, colors and fields with a list are marked as a whole when you open them, so you can just type the new value.

## Reset

There is one button for it, at the top right: **↺ Reset**. It asks what should go back to how it was at first:

- **Only** the setting that is marked (`Delete` does the same without asking),
- **the page** you are on,
- or **everything**, shortcuts and programs too. That one asks once more.

A click too many? **Undo the last reset** is in the same list, even tomorrow.

## The page it opens with

The first one. With `settings_page = last` (page **System**) it's the one you were on when you closed it.

## Lists where you can type

Where there are many choices, such as fonts, a list opens. Type to make it shorter. Where the list only has **ideas**, such as the letters of
snowflakes, you can type something of your own.

Nothing you type can break the desktop. If a value makes no sense, a message says what it should look like, and the old one stays.

![Searching the settings for a clock](images/settings-search.webp)

## Choosing a picture

Your profile picture, the picture of the letterscape and the ones for your wallpaper are chosen in a window of their own. The folders are at the left, small pictures at the right. Click one to see it bigger, and press the button at the top or click twice to take it. Typing looks for a name in the folder you're in.

RuneWM only looks into the folder that is open in front of you. It never goes through your files to find pictures by itself.

![Two pictures are chosen, the button at the top adds them](images/choose.webp)

## The words

The same thing has the same name on every page. Here are the ones you'll meet all the time:

| Says | Means |
| --- | --- |
| `ᚱᚢᚾᛖᛋ` | RuneWM's own way to do it, with runes. In the file it's `runes` for effects and icons, and `own` for frames |
| as windows, as menus, as Curve | the same as over there. Change it there and it changes here |
| from the theme | the color your theme has for it |
| auto | RuneWM picks what fits. The line below tells you how |
| usual | what it is when you don't touch it |
| none, off | not there, or not happening |

## Descriptions

Every setting has a line that says what it does. When you know them all, turn them off with **Descriptions** at the top. More fits on the screen then.

## Runesmith

The switch next to it. Turn it on and the settings for the deep end show up: shaders, own frames for the active and the other windows, single curves for every animation, parts of the bar,
things that run when something happens.

What is in there and what isn't? A setting is for runesmiths when one of these is true:

- you have to know how to write it, such as a rule for some windows,
- it only fine-tunes something that already has a simple setting,
- or it can easily make things look broken.

Everything else is always there. If you never turn it on, you miss nothing that a normal desktop has. A setting you have changed yourself also stays where you can see it,
with Runesmith on or off.

Settings that depend on another one are hidden while they'd do nothing. The snow settings are gone when it doesn't snow, for example. The search finds them anyway.

## Straight to a page

`runewm msg do settings bar`, or a shortcut: `bind = super+f11 = settings wallpaper`.

## Trying out a screen

A new resolution, refresh rate, scale or rotation asks **"Keep the screen like this?"** No answer in 12 seconds means no, and the old one comes
back. So you can't lock yourself out with a black screen.

## The pages

| Page | About |
| --- | --- |
| **Looks** | whole desktops, and your own ones. See [Looks](Looks.md) |
| **Theme** | colors, font, day and night, the letters things are made of |
| **Wallpaper** | picture, letters, snow |
| **Desktop** | icons, widgets, screen corners |
| **Windows** | tiles or free, frame, gaps, title, buttons, shadow, [pockets](Modes-and-Pockets.md) |
| **Snapping** | where windows land when you throw them at an edge |
| **Animations** | which, how fast, which curve |
| **Bar** | where, how, what's on it |
| **Menus** | app menu, power menu, window list, clipboard. See [Menus](Menus.md) |
| **Dock** | what's in it, where, how it looks. See [Dock](Dock.md) |
| **Control center** | its tiles and sliders. See [Control center](Control-Center.md) |
| **Screen** | resolution, scale, rotation, light, magnifier, screenshots, what happens when you're away |
| **Sound** | speakers, microphone, and the [desktop sounds](Notifications-and-Screenshots.md#sounds) |
| **Notifications** | which corner, how long, do not disturb, the quick display |
| **Mouse** | speed, scrolling, touchpad, swipes, pointer |
| **Keyboard** | layouts, special keys, repeat |
| **Shortcuts** | all of them |
| **Account** | your name and picture, and the [login screen](Login-Screen.md) |
| **Lock screen** | when it locks, and how it looks. See [Lock screen](Lock-Screen.md) |
| **Programs** | your terminal, browser and files, what starts by itself |
| **Rules** | other settings for some windows |
| **System** | what your PC is made of, and the two switches from above |

All of them line by line: [Settings Reference](Settings-Reference.md).

## Where it's saved

In `~/.config/runewm/config`. The window only changes the line you changed. Your own comments and the order of the file stay as they are.
See [Configuration Files](Configuration-Files.md).
