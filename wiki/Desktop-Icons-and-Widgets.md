[RuneWM](../README.md) › [Wiki](README.md) › **Desktop Icons and Widgets**

# Desktop Icons and Widgets

The wallpaper isn't only there to look at. Your files can lie on it, and so can a clock, a calendar and whatever else you come up with.
It's all on the page **Desktop** in the settings. Or right click an empty spot.

![Icons drawn with letters, a clock made of runes, a calendar, notes and the weather](images/widgets.webp)

With tiles you see it when a workspace is empty, or with `Super+D`. With `window_mode = free` you see it around your windows.

## Icons

RuneWM shows what is in your **Desktop** folder, plus your home folder and the trash.

| To | Do |
| --- | --- |
| open something | double click it, or `Enter` |
| pick more than one | drag a box around them, or click with `Ctrl` |
| move one | drag it. It stays where you put it, also after a restart |
| put it in a folder | drop it on that folder |
| open it with an app | drop it on that app, or right click, **Open with** |
| give it to an app | drag it into the app's window |
| get a file out of an app | drag it onto the desktop, or onto a folder there |
| throw it away | `Delete`, or drop it on the trash |
| rename it | `F2`, or right click, **Rename** |
| pick all | `Ctrl+A` |
| copy files, paste files | `Ctrl+C`, or right click. Works together with your file manager |
| put an app on the desktop | open the app list, right click the app |

The arrow keys go from icon to icon. The keys only count after you clicked an icon, and only while no window has the keyboard. So nobody deletes a file by accident.

**Nothing is deleted for good** unless you empty the trash, and that asks first. A name that is taken isn't written over.

### Dragging files into apps and out of them

Pick up an icon and carry it over a window. It gets small so you can see what's below, and a number says how many files you hold. Let go, and the app has them.

- **It's always a copy.** The file on your desktop stays, whatever the app does with it. The same goes for files that come from an app: RuneWM copies them and leaves the old ones alone.
- **The window is on another workspace?** Rest on that workspace in the bar for half a second, still holding the icon, and it opens. Resting on a window's name brings that window up.
- **Changed your mind?** `Escape`, and everything is back where it was.

Two things don't work: old X11 apps can't take part, and a picture from a web page often comes without a file, only with an address. RuneWM tells you when that happens. Save it with a right click instead.

### How they look

```
icons_look = letters
icons_size = 64
icons_names = on
icons_side = left
icons_order = own
```

| `icons_look =` | |
| --- | --- |
| `letters` | drawn with letters, like everything here |
| `symbols` | simple symbols in the colors of your theme |
| `pictures` | the icons you know from other desktops. Pictures show what's in them. Needs ImageMagick and an icon theme |

`icons_order` is `own`, `name`, `kind`, `date` or `size`. If you drag one while they're sorted, the order becomes your own again.

There's much more on the page:

| Setting | |
| --- | --- |
| `icons_size` | from 24 to 256 |
| `icons_colors = #ff9ec4 #9fd8ff` | from the top of an icon to its bottom |
| `icons_plate` | `panel` or `frame`: something behind each one |
| `icons_mark` | what a picked one gets: `panel`, `frame`, `corners`, `invert` |
| `icons_gap`, `icons_margin` 🔨 | room between them, and to the edge |
| `icons_name_at = beside` | the names on the right, like a list |
| `icons_rows` 🔨, `icons_bottom`, `icons_side` | in which direction they fill the screen |
| `icons_arrive` | how they come back when the last window is gone: `fade`, `wave`, `drop` |
| `icons_endings = off` | "holiday" instead of "holiday.png" |

### Draw your own 🔨

`icons_drawings = icons.txt` is a text file with your own drawings. Eight letters wide, four lines high:

```
[folder]
 .--.___
 |      |
 |      |
 '------'

[text .md]
 ,-----.
 | === |
 | ==  |
 '-----'

[My File.txt]
   /\
  /  \
 / :) \
 '----'
```

In the brackets: a kind (`folder`, `home`, `trash`, `app`, `document`, `text`, `code`, `picture`, `music`, `video`, `archive`, `other`), an ending, or the whole name of a file. More than one goes, too.
The most exact one wins. It's read again whenever you save it.

`icons_open = single` opens with one click. `icons_folder = ~/Things` shows another folder. `icons_hidden = on` also shows files that begin with a dot.
`icons = off` leaves the wallpaper alone.

### Apps with a red question mark

A file that ends in `.desktop` can start any program, and it can call itself whatever it wants. So one that didn't come from you doesn't start at once. RuneWM asks
you first. Say **I know it, let it start** and it never asks about this one again.

## Widgets

| | |
| --- | --- |
| `widget_clock` | the time in big letters |
| `widget_calendar` | this month |
| `widget_system` | processor, memory, disk, temperature, network, and how long the PC has been on |
| `widget_music` | what is playing, with buttons |
| `widget_notes` | a text file of yours. Click it to write |
| `widget_picture` | the **letterscape**: a picture, made of letters |
| `widget_rune` | the rune of the day, its name and what it stands for |
| `widget_pc` | the rock, and what is in your computer. A fastfetch that never goes away |
| `widget_graph` | processor, memory or network over the last minutes: `widget_graph_of` |
| `widget_countdown` | the days until something: `widget_countdown_to = 12-24` |
| `widget_todo` | a list to tick off with the mouse |
| `widget_timer` | time to work, then a break |
| `widget_weather` | now and the next days, as pictures made of letters |
| `widget_keys` | the shortcuts you want to learn |

Turn them on with a right click on the desktop, **Widgets**. Then drag them where you want them. Near a corner or a side they snap to it.

In the file it's a place, or two numbers: percent from the left and from the top.

```
widget_clock = top
widget_calendar = topright
widget_system = topright
widget_notes = 20,75
```

Two in the same place don't cover each other, they line up. The places are `topleft`, `top`, `topright`, `left`, `middle`, `right`, `bottomleft`, `bottom` and `bottomright`.

`widget_fixed = on` locks them, for people with nervous hands.

### Their frame

`widget_frame = frame` gives them the same frame as your windows. `panel` is a plain box. `none` leaves only the text on the wallpaper, which looks best on a calm one.
`widget_opacity` lets the wallpaper shine through.

`widget_size = 1.5` makes all of them bigger. One alone, too: `widget_calendar_zoom = 2`. `widget_colors = #ff9ec4 #9fd8ff` gives them their own colors, and `widget_titles = off` takes the names out of the frames.

`widget_color = clock #ff9ec4 #ffffff #201018` 🔨 dresses only one of them: its accent, its text, and what is behind. One line for each, and widgets of your own can have it, too.
`widget_gap` and `widget_margin` 🔨 are the room between them and to the edge.

### The clock

```
widget_clock_style = runes
widget_clock_size = 2
widget_clock_text = %H:%M
widget_clock_date = %A, %d %B
```

`blocks`, `runes`, `digits`, `lines`, `hands` (a round one), `binary` (for people who like to explain it) or `plain`. With `blocks` you can pick the letter that the blocks are made of: `widget_clock_letter = @` 🔨. `widget_clock_text` 🔨 is the time itself, with the codes of the clock.

### The notes

`widget_notes_file = notes.txt` 🔨 is beside your config. Any other path works too. A line that begins with `- [x]` is done, so it's shown darker.

### The list

![A to-do list, a timer, the weather and a list of shortcuts](images/widgets-new.webp)

A click ticks something off, another click brings it back. **[+ add]** opens a line to write in. Press Enter for the next thing, and Enter on an empty line when you're done. **[clear done]** takes away what is ticked.

It's a plain text file, `todo.txt` beside your config, so you can open it in any editor. `widget_todo_file` 🔨 can be your own Markdown file. RuneWM only touches the line you click:

```
# Home
- [x] make a list
- [ ] water the plants
buy bread
```

`widget_todo_done = off` hides what is ticked. `widget_todo_lines = 20` makes room for people with plans.

### The timer

`widget_timer_minutes = 25` and `widget_timer_break = 5` are the usual ones. When the time is up it tells you, even in quiet hours, and the break starts by itself. `0` is for no break.

It works without the mouse and without the widget, too:

```
bind = super+f9 = timer
bind = super+shift+f9 = timer reset
on = timer paplay ~/Music/gong.ogg
```

### The weather

```
widget_weather = topright
widget_weather_place = Hanoi
widget_weather_units = celsius
widget_weather_days = 3
```

The weather comes from [Open-Meteo](https://open-meteo.com), which is free and needs no account. RuneWM sends them the place you typed and nothing else, twice an hour, and only while the widget is on. It never guesses where you are. If you'd rather not type your city, two numbers are fine: `21.03,105.85`.

Without internet you see the last weather for up to six hours. It needs `curl`.

### The shortcuts

`widget_keys_show` 🔨 is what they do, with commas, in the words of [`bind`](Keybindings.md):

```
widget_keys_show = apps, terminal, close, workspace 2, dock 1
```

You never write the keys. They're taken from your shortcuts, so they're right even after you change one.

### The letterscape

```
widget_picture = bottomright
widget_picture_file = ~/Pictures/cat.jpg
widget_picture_size = 16
```

The size is in lines of letters. A `.txt` file with your own art works as well.

## Your own widgets

A name, a place, seconds, and a command 🔨. Whatever the command prints is on your desktop, **with its colors**.

```
widget = moon topright 3600 curl -s 'wttr.in/moon?F'
widget_click = moon firefox https://wttr.in/moon
```

More of them:

```
# the last things you did in a project
widget = work bottomleft 60 git -C ~/project log --oneline -8 --color

# the biggest eaters of memory
widget = eaters right 5 ps -eo comm,%mem --sort=-%mem | head -6

# a rune for every day
widget = rune 50,80 3600 shuf -n1 -e ᚠ ᚢ ᚦ ᚨ ᚱ ᚲ ᚷ ᚹ ᛏ
```

- It runs again so many seconds after it ended.
- A program that never ends can draw a new page whenever it likes. It has to print a form feed before each page: `printf '\f'`.
- They can be dragged like the others. RuneWM writes the new place into your config.
- A command that prints nothing shows nothing. No empty box.
- Like all commands in the config, they run as you. Read what you copy from strangers.

## Screen corners

Push the mouse into a corner, and something happens:

```
corner_topleft = apps
corner_bottomright = desktop
```

`overview` is a good one, too. Anything that a [shortcut](Keybindings.md) can do works here, `run firefox` too. While you drag something, and in full screen, the corners sleep. So no menu in the middle of a game.

## A wallpaper that changes

One after the other, by the clock, or by day and night: [Wallpaper and Snow](Wallpaper-and-Snow.md). **Next wallpaper** in the right click menu doesn't wait.

## What it can't do

Old X11 apps can't take files that you drag from the desktop. Copy and paste works there.
