[RuneWM](../README.md) › [Wiki](README.md) › **Menus**

# Menus

The page **Menus** in the settings: the app menu, the power menu, the list of windows, and everything you copied.

## The app menu

`Super+Space`. Type a few letters, press `Enter`.

| Setting | |
| --- | --- |
| `apps_view = grid` | tiles instead of a list. `apps_columns` 🔨 says how many beside each other |
| `apps_icons = runes` | the first letter of each app as a rune, on a tile of its own color. Or `signs`, or `pictures` |
| `apps_order = often` | what you use the most comes first. `last` is what you used last |
| `apps_first = firefox, kitty` | always at the top |
| `apps_hidden = avahi discover` | never again |
| `apps_more = on` | what apps can do gets lines of its own, such as "New private window" |
| `apps_at = button` | it opens at the button of the bar. Also `top`, `bottom`, `left`, `right`, `middle` |

Right click an app to put it on the desktop.

### It does more than apps

| Type | Get |
| --- | --- |
| `12*7` | 84. `Enter` copies it |
| `200*15%` | 30 |
| `>htop` | runs the command, just like that or in a terminal. Anything goes |
| `htop` | the same, if no app is called like that but a program is |
| `?how to cook rice` | looks it up on the web |

The web is off until you pick a search engine: `apps_web`. Then `Enter` looks up whatever no app is called, and running it as a program is one line further down. So `kill bill` only finds you a film.

All of them can be turned off. `apps_sums`, `apps_commands`.

## The power menu

`Ctrl+Alt+Del`, or the button in the bar.

```
power_items = lock user suspend logout restart shutdown
power_ask = on
```

`power_items` is what's in it, in your order. `user` is **Switch user**, and it only shows up if RuneWM's [login screen](Login-Screen.md) is on and there is more than one of you. There's also `screen` (only turns it off), `hibernate`, and `firmware`, which restarts into the settings of your mainboard.
`power_ask = on` wants a second press before anything that ends your work.

The icons are typed, as everything here:

```
  .--.      _.._ zZ   .-----.      .---.        |
  |  |    .' .-'z     |     |     /     \|   .' | '.
.-'--'-.  |  |        |   --+->  |     --'  |   |   |
|  ()  |  |  '.__.    |     |     \     /   |       |
'------'   '-.__.'    '-----'      '---'     '.___.'
```

| `power_look =` | |
| --- | --- |
| `ascii` | what you see above |
| `lines` | drawn with `╭─╮` |
| `runes` | one big rune each |
| `symbols` | small pictures, if you really want them |
| `own` | yours |

![The power menu with typed icons, with lines, with runes, and with somebody's own](images/power-menus.webp)

With `own` there is a field for each of them: `power_lock`, `power_user`, `power_screen`, `power_suspend`, `power_hibernate`, `power_logout`, `power_restart`, `power_firmware` and `power_shutdown`.
Write `\n` where a new line begins, and quotes around it if there are spaces at an end. An empty one stays the typed one.

```
power_look = own
power_lock = " ___ \n(o,o)\n<  .>\n-"-"-"
power_shutdown = 雪
```

One letter or fifty, every icon gets as big as the others.

- `power_size` is how big they are, `power_title = See you, {user}` a word above them. It knows `{user}`, `{host}`, `{up}` (how long the computer is on) and the codes of the clock.
- 🔨 `power_columns = 3` makes lines of three, `power_labels = Lock, Nap, Bye, Again, Off` gives them other names, and `power_colors` runs from the first icon to the last.

## The list of windows

`Alt+Tab`. Hold `Alt`, press `Tab` until the right one is marked, let go.

`windows_view = pictures` shows each window as a small picture, live. A film goes on playing in there. `windows_of = workspace` only shows the ones you see.

## The clipboard

It remembers what you copied. **It's off until you turn it on**, because that's something you should decide yourself:

```
clips = 30
```

Then `Super+V` shows the last 30 texts. Type to search, `Enter` puts one back into the clipboard, `Delete` takes it out of the list.

- Passwords from password managers are never kept. They mark them as secret, and RuneWM respects that.
- It's only in memory. Log out and it's gone. Nothing is written to disk.
- Texts only, no pictures. Very long ones (over 1 MB) are left out.
- The last text stays in the clipboard, even after you closed the app it came from. Without `clips` it goes with the app, as everywhere.
- `clips = 0` forgets everything at once.

## All menus

`menu_row` 🔨 is how high a line is, and `menu_mark` how the marked one looks: `panel`, `line`, `letter` or `invert`. `menu_dim` darkens the rest of the screen.

`menu_frame` is the line around them, see [Frames and Titles](Frames-and-Titles.md). `apps_prompt` is what stands in the empty field of the app menu.

`settings_width` and `settings_height` 🔨 make the settings bigger or smaller.

How they appear is on the page [Animations](Animations.md). They come from the side where their button is.
