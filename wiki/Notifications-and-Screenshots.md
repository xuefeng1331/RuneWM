[RuneWM](../README.md) › [Wiki](README.md) › **Notifications and Screenshots**

# Notifications and Screenshots

## Notifications

They come from the apps, and RuneWM shows them in a corner: page **Notifications**.

| Click | Does |
| --- | --- |
| on the card | what the app had in mind, such as opening the message |
| on a button | that |
| on ✕, or with the right button anywhere | close it |

| Setting | |
| --- | --- |
| `notes = topright` | any corner, or the middle of the top or the bottom |
| `notes_style` | `card`, `small`, or `line`: everything side by side |
| `notes_time = 6` | seconds. An app can ask for another time, unless `notes_own_time = off` 🔨 |
| `notes_warn_time` | how long urgent ones stay. `0` is until you click them |
| `notes_wait = on` | they stay as long as the mouse is on one |
| `notes_countdown` | shows the time that is left, as a `line` or in `letters` |
| `notes_picture` | the photo or the icon that comes along. `letters` paints it with letters |
| `notes_most = 3` 🔨 | not more than three at once |
| `notes_group = on` | one for each app. For that one friend who sends every word on its own |
| `notes_newest_first = on` | a new one comes at the top, and the others make room |
| `notes_click = close` | a click only takes it away, and opens nothing |
| `notes_colors` 🔨 | two colors: the name of the app, and warnings |
| `quiet = on` | do not disturb. Only urgent ones come through |

Up to 20 can wait. If there are more than fit on the screen, the rest shows up when there is room. So a program that has gone mad can't cover your screen with a thousand cards.

### Do not disturb

`quiet = on`, or a right click on the bell. It can also turn itself on:

```
quiet_hours = 22:00-07:00
quiet_fullscreen = on
quiet_apps = Discord, Steam
```

At night, over a game or a film, and never again for these two apps. You find all of them in the bell later. Urgent ones always come through.

### With the keyboard

```
bind = super+n = notes click
bind = super+shift+n = notes dismiss
bind = super+ctrl+n = notes list
bind = super+shift+d = set quiet toggle
```

`click` does what a click on the newest one does. `dismiss` closes it, `clear` closes all, `list` opens the bell.

### When one comes

```
on = notification ~/bin/blink-the-lamp
```

`$RUNEWM_APP` and `$RUNEWM_TITLE` say what it's about. For a sound you don't need this, see [Sounds](#sounds). Please don't write `on = notification notify-send …`. That one makes a notification about a notification about a notification.

RuneWM is the notification service itself. Don't start `dunst` or `mako` next to it, they'd have nothing to do.

### The ones you missed

The bell in the bar keeps them, even after the cards are gone. A number shows how many are new. Click a line to open what it's about. A right click on the bell turns on
**do not disturb**. It's the part `notifications` of [The Bar](The-Bar.md).

## Sounds

RuneWM is quiet until you want something else. On the page **Sound** you can give a sound to

| Setting | When |
| --- | --- |
| `sound_note` | a notification comes |
| `sound_warning` | a warning comes, such as an empty battery |
| `sound_shot` | a screenshot is taken |
| `sound_volume` | you change the volume |
| `sound_welcome` | you've logged in |

The list has the sounds of your system. Put your own (`ogg`, `wav`, `flac`, `mp3`, `opus`) into `~/.local/share/sounds` and they are in it, too. A path works as well. You hear each one as soon as you pick it.

`sounds_loud` is how loud they are. In **do not disturb** there's no sound for notifications, but warnings still have theirs. Programs that make a sound themselves can ask for silence, and get it.

It needs `pw-play` or `paplay`. One of them comes with every PipeWire or PulseAudio.

## The quick display

Press a volume key, and something shows how loud it is now. Only when the bar can't, for example in full screen or when you took the volume out of it. `quick = on` shows it always, `off` never.

| Setting | |
| --- | --- |
| `quick_for` 🔨 | which ones: `volume mic brightness language caps workspace` |
| `quick_style` | `blocks`, `line`, `number`, or `runes`, which light up one after the other |
| `quick_words = off` | leaves out the number beside it |
| `quick_colors` 🔨 | from its beginning to its end |
| `quick_at` | `bottom`, `top`, `middle`, or upright at the `left` or `right` |

## Screenshots

| Press | Get |
| --- | --- |
| `Print` or `Super+Shift+S` | draw a box with the mouse. `Esc` if you changed your mind |
| `Shift+Print` | the whole screen |
| `Ctrl+Print` | the window, with its frame. While a menu or the settings are open, it's them |

All of them work while the settings or a menu are open, and those stay open.

The picture is in your pictures folder, under `Screenshots`, with the date as its name. It's also copied, so you can paste it right away.

Page **Screen** has the rest:

| Setting | |
| --- | --- |
| `shots_folder`, `shots_name` 🔨 | where, and what it's called. The same codes as in the [clock](The-Bar.md#clock) |
| `shots_save`, `shots_copy` | as a file, into the clipboard, or both |
| `shots_delay = 3` | three seconds to open that menu |
| `shots_pointer = on` | with the arrow of the mouse |
| `shots_then = satty -f` 🔨 | opens it in a program to draw on it |

It needs `grim`, `slurp` and `wl-clipboard`. Your own way works as well:

```
bind = print = run grim -g "$(slurp)" - | satty -f -
```
