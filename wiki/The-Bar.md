[RuneWM](../README.md) › [Wiki](README.md) › **The Bar**

# The Bar

The bar is on top, at the bottom, on the left or on the right. Or it's gone. Page **Bar** in the settings (`Super+comma`).

You don't have to write anything to change it. Every part has its own line under **Parts**: left, middle, right or off. This page also shows the lines of the
config file, because they're easier to copy.

## Where, and what it looks like

![The five styles: pills, island, boxes, solid and slim](images/bars.webp)

| | |
| --- | --- |
| `bar = top`, `bottom`, `left`, `right`, `off` | which side. On the left and the right everything is stacked |
| `bar_style = pills` | every part in its own rounded box. The usual one |
| `bar_style = island` | one floating pill for everything |
| `bar_style = boxes` | `[ like ] [ this ]` |
| `bar_style = solid` | one strip from edge to edge |
| `bar_style = slim` | one line of text, as low as a letter. For small screens and people who miss their terminal |
| `bar_margin` | how far it is from the edge. `10` makes it hover |
| `bar_height`, `bar_width` | how high it is at the top or the bottom, how wide on a side |
| `bar_opacity = 0` | only the text is left |
| `bar_hide = on` | it hides, and comes when the pointer is at that edge |

With `bar = off` the shortcuts still work, and `Super+Space` starts apps.

And finer:

| | |
| --- | --- |
| `bar_length = 60`, `bar_align` | how long it is, and where it sits: `start`, `middle`, `end` |
| `bar_gap`, `bar_radius` | room between the parts, and how round they are |
| `bar_border`, `bar_border_colors` 🔨 | a line around the pills |
| `bar_colors`, `bar_text_colors` 🔨, `bar_icon_colors` 🔨 | one color, or a few that run from one end to the other |
| `bar_shows = icons` | only icons. The rest is in their tips |
| `bar_separator = ᛫` | something between the parts |
| `bar_join = off` | a box for every small part. Usually those side by side share one |
| `bar_air = 6` 🔨 | how much stays free on both sides of the clock, in percent of the bar. Long names end earlier then |
| `bar_wheel` | what the wheel does on the rest of the bar: `workspaces`, `windows`, `volume`, `off`. On the workspaces it always goes through them |

Rest the mouse on a part and a **tip** says what it is. `bar_tips = off` if you know them all by now.

A song that is in the title of the window already is only an icon. Nobody has to read it twice.

If the screen is too small for everything, parts first become icons, and then the less important ones leave. Nothing is ever cut in half.

## The parts

| Part | Shows | Click | Right click | Wheel |
| --- | --- | --- | --- | --- |
| `apps` | ❄ | all apps | | |
| `workspaces` | the numbers | go there | | next, previous |
| `windows` | a button for each open window | show or hide it | its menu. The middle button closes it | |
| `title` | the active window | | its menu | |
| `clock` | date and time | a calendar | | |
| `media` | the song | player with a cover | pause | next, previous |
| `cpu`, `ram`, `temp`, `disk`, `traffic` | how your computer is doing | all of it in one list | | |
| `tray` | icons of apps in the background | what the app wants | its menu | |
| `ime` | the language you type in (Fcitx) | pick another one | on or off | |
| `language` | the keyboard layout | the next one | the one before | |
| `volume` | how loud | [sound](#sound) | mute | louder, quieter |
| `mic` | the microphone | [sound](#sound) | mute | louder, quieter |
| `network` | Wi-Fi, cable, VPN | [network](#network) | | |
| `bluetooth` | what is connected | [Bluetooth](#bluetooth) | | |
| `brightness` | the light of a laptop | a slider | | brighter, darker |
| `battery` | how full | | | |
| `notifications` | a bell, with a number | [everything you missed](#notifications) | do not disturb | |
| `window_mode` | tiles or free windows | the other one | | |
| `tiling` | the [layout](Windows-and-Tiling.md#six-layouts) of the tiles | the next one | the one before | |
| `overview` | | [all workspaces at once](Overview-and-Gestures.md) | | |
| `control` | | the [control center](Control-Center.md) | | |
| `settings`, `power` | | the settings, the power menu | | |
| `sharing` | who sees your screen | [a list of them](Recording-and-Sharing.md) | | |
| `mode` | the [mode](Modes-and-Pockets.md) that is on | leave it | | |
| `line` | a line between parts | | | |

A right click on a part that has nothing of its own to show opens the settings of the bar.

You can also **drop a window on a workspace**: drag it there, and it flies in.

`sharing` and `mode` come by themselves when there's something to say. You can place them, but you can't miss them.

Parts for things your computer doesn't have aren't shown: no Bluetooth, no battery, no second keyboard layout, no part.

The dots of `cpu` are the last moments, the newest on the right. They move left as new ones come. Numbers are always as wide as their biggest value, so nothing
jumps around when your CPU goes from 9 % to 10 %.

![The menus for sound, network and notifications](images/bar-menus.webp)

## The input method

If you type with Fcitx, one button says how: `en`, `vi`, or what your method calls itself. A click opens the list of them, a right click switches it on and off.
Fcitx has an icon of its own for the tray. RuneWM leaves it out, because two buttons for the same thing are one too many.

```
ime_shows = name
ime_names = en EN, vi Tiếng Việt
```

`ime_shows` is `letters`, `name` or `icon`. With `ime_names` you choose the words: first what the method calls itself, then what the bar should say.

## Sound

A click on `volume` or `mic` opens it.

- **Volume** and **microphone** each have a slider and a mute button.
- **Speakers and microphones**: click one to use it.
- **Apps**: everything that makes a sound right now has its own slider. So the game can be loud and the browser quiet.

It needs `wireplumber`, which every desktop with PipeWire has.

## Network

- The Wi-Fi networks around you, the strongest first. Click one to join. A locked one asks for its password.
- The one you're in: click to leave it.
- Cables and VPNs with a switch.
- **Forget a network**, if you've told it the wrong password for good.

It uses NetworkManager. Networks that want more than a password, such as the ones at a university, are for `nm-connection-editor`.

## Bluetooth

A switch, the devices you know, and a search for new ones. Click one to connect or to pair it. If it wants a number compared, RuneWM shows it to you.

It needs `bluez`, and something that can do Bluetooth inside your computer.

## Notifications

The bell keeps what you've missed. Click a line to open what it's about, clear one, or clear all. A right click on the bell is **do not disturb**.
More on the page [Notifications and Screenshots](Notifications-and-Screenshots.md).

## Without a mouse

`Super+B`, and the keys are on the bar.

| Press | To |
| --- | --- |
| `←` `→` or `Tab` | go from part to part. On a side of the screen it's `↑` `↓` |
| `Enter` | click |
| `Shift+Enter` or `Menu` | right click |
| `Delete` | the middle button |
| `↑` `↓` | the wheel: louder, quieter, brighter |
| `Esc` | leave |

Type anything else and it goes to your window, as if nothing had happened.

## Which part goes where

Three lists: left, middle, right. On a side of the screen that's top, middle and bottom. The settings have a line for each part that says where it goes, and the three lists for the exact order. Just click into one and type.

```
bar_left = apps workspaces title
bar_center = clock
bar_right = tray ime volume network bluetooth notifications settings power
```

A taskbar like the one on your parents' computer:

```
bar = bottom
bar_style = solid
bar_left = apps windows
bar_center =
bar_right = tray ime network volume clock notifications
window_mode = free
```

## One part, your way 🔨

Another icon, other colors, another click. For any part, as many lines as you want:

```
part_icon = volume ᛒ
part_text = cpu CPU {}
part_color = cpu #ff8899 #ffffff #402030
part_click = clock right run kitty -e calcurse
```

In `part_text`, `{}` is what the part usually says. The three colors are the icon, the text, and what's behind. The clicks are `left`, `middle`, `right`, and `up` and `down` for the wheel. After that comes anything a [shortcut](Keybindings.md) can do.

## Small icons as letters

`signs = letters` turns every small icon into a letter: in the bar, the menus and the settings. No icon font needed. Single ones 🔨:

```
sign = bell ♪
sign = wifi ))
```

A wrong name gets you a list of the right ones.

## Space and patience 🔨

`bar_pad` is the room before and after what a part says. `bar_tips_after = 0` shows the small tips at once, and `bar_hide_after = 800` gives a bar that hides a moment before it goes.

## Graphs and numbers

`graph_style` is `bars`, `blocks`, `dots`, `line` or `letters`, and `graph_length` 🔨 how far back it goes. `cpu_shows = graph` leaves out the number. `ram_shows` is `used`, `total`, `percent` or `free`.

## Workspaces

`bar_workspaces = 5` is how many are always there. `workspace_letters` are their names. One letter for each, or whole words with spaces between:

```
workspace_letters = 一二三四五六七八九十
workspace_letters = ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾ
workspace_letters = ●●●●●●●●●●
workspace_letters = web chat code music
```

`workspace_colors = #ff9ec4 #ffffff #5a3a4c` 🔨 is the current one, those in use, and the empty ones. A fourth color is for workspaces where a window wants you.

`workspace_marker` is how the current one is marked: `block`, `line`, `frame`, `letter` or `dots`. It slides over when you go somewhere else. `workspace_empty` is for those without windows: a `dot`, their `letter`, or `hidden`. Whole words are always there, since a name you can't read is no name.

## Clock

The same codes as the `date` command. `man date` has all of them.

| Write | Get |
| --- | --- |
| `%H:%M` | 21:05 |
| `%I:%M %p` | 09:05 PM |
| `%a %d %b  %H:%M` | Sun 27 Dec  21:05 |
| `%H:%M:%S` | 21:05:09. It costs a bit more, as it draws every second |

On the left or the right side there is little room, so `clock_side` counts there. Each word gets a line of its own.

`sunday = on` lets the weeks in the calendar begin on Sunday.

## Your own parts

This is where it gets fun 🔨. A name, a number of seconds, and a command. Whatever the command prints is in the bar.

```
module = home 60 df -h --output=avail ~ | tail -1
module_click = home dolphin
bar_right = home cpu ram volume settings power
```

1. `module` makes it. It runs again so many seconds after it ended.
2. `module_click` is what a click does. You can leave it out.
3. Put its name in one of the three lists, or you won't see it.

If you give it the name of a part that's already there, yours is used.

Some more to steal:

```
# how warm the graphics card is (NVIDIA)
module = gpu 5 echo "$(nvidia-smi --query-gpu=temperature.gpu --format=csv,noheader)°C"

# weather
module = weather 1800 curl -s 'wttr.in/?format=%c%t'

# updates that are waiting (Arch, needs pacman-contrib)
module = updates 3600 echo "$(checkupdates | wc -l) updates"
module_click = updates kitty sh -c 'sudo pacman -Syu; read'

# since when it's running
module = up 60 uptime -p
```

- A command that **keeps running** can print a new line whenever it likes. The last line counts. That costs less than asking again every second.
- A line can have up to 200 letters. Colors and other control codes are taken out.
- Commands run in `sh`, as you. They stop when RuneWM stops or when you take them out of the file.
- Nothing shows up? Run the command in a terminal first. An empty line doesn't change anything.

Do you need more room than one line? Then make it a [widget](Desktop-Icons-and-Widgets.md#your-own-widgets).

## Another bar

Any bar that uses `wlr-layer-shell` works, waybar and Quickshell for example: `bar = off` and `start = waybar`. Ready-made parts for Hyprland's
workspaces won't know RuneWM, though. [Scripting](Scripting.md) has what you need to write your own.
