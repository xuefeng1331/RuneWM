[RuneWM](../README.md) › [Wiki](README.md) › **Dock**

# Dock

The apps you always need, and those that are open, along one side of the screen. It's off at first. Turn it on in the settings, on the page **Dock**, or with one line:

```
dock = on
```

![Three docks: typed icons, normal icons with numbers, and simple signs](images/dock.webp)

## With the mouse

| | |
| --- | --- |
| click | starts the app, or brings its window to the front |
| click again | goes to its next window. With only one, it hides it |
| wheel | goes through its windows |
| middle click | one more window |
| right click | its windows, what the app can do, keep it in the dock, close all |
| drag | a new place. Let go outside, and it's out of the dock |
| right click on an empty spot of it | the settings of the dock |

`Escape` while you drag puts everything back.

An app that is only there because it's open can stay for good: drag it to its place, or choose **Keep in the dock** in its menu.

## With the keyboard

`Super+Ctrl+1` to `9` click on the first nine things. In your own shortcuts:

```
bind = super+grave = dock 2
bind = super+shift+d = dock
```

`dock` alone shows a dock that hides, and hides it again.

## What is in it

One line, with commas:

```
dock_items = menu, terminal, files, browser, open, trash
```

| Word | What it is |
| --- | --- |
| the name of an app | as in the app menu, such as `Firefox` |
| `terminal`, `files`, `browser` | the ones you chose on the page **Apps** |
| `open` | the place for apps that are only open. Without it they are at the end |
| `menu` | the app menu |
| `desktop` | hides all windows, and brings them back |
| `trash` | opens it in your file manager |
| `\|` | a line between two groups |
| `night`, `sound`, `lock` … | every [tile of the control center](Control-Center.md#tiles), your own ones too |

A name that isn't there, because you removed the app, is skipped. Install it again and it's back.

If you don't want to see open apps at all, or only those of this workspace:

```
dock_windows = here
```

## Where it is

```
dock_at = left
dock_align = start
dock_hide = windows
dock_open = runes
dock_close = slide
```

- `dock_at` is `bottom`, `left`, `right` or `top`. If the bar is there already, the dock is next to it.
- `dock_align` is `start`, `middle` or `end`.
- `dock_hide` is `never`, `windows` or `always`. With `never`, windows leave room for it. With `windows` it goes away when one needs the room. Push the mouse against that side of the screen, and it comes back.
- `dock_open` and `dock_close` are the [effects](Animations.md) it comes and goes with. `same` is what your menus do, `slide` takes it behind the edge of the screen.

## How it looks

```
dock_icons = letters
dock_size = 48
dock_grow = 140
dock_look = frame
dock_marks = dots
```

- `dock_icons`: `letters` types the icons, `pictures` shows them as the apps drew them, `runes` takes the first letter of each app as a rune, `signs` has one color and simple shapes.
- `dock_grow` is how big an icon gets under the mouse, in percent. `100` turns it off.
- `dock_look`: `frame` is the one your [menus](Menus.md) have, letters included. `plain`, `line` and `nothing` are quieter.
- `dock_marks`: `dots`, `line`, `number`, `tile` or `off`, for apps that are open. The one you are using has the bright one.
- `dock_start`: while an app starts, its icon hops (`hop`), or rolls through runes (`runes`).
- `dock_counts` shows how many notifications of an app you missed.

If there are too many icons for the screen, all of them get smaller. Nothing falls off the edge.

## Your own icons 🔨

A name, letters, and colors from the top down if you like:

```
dock_icon = Firefox ᚠ #ff8800
dock_icon = kitty >_ #a6e3a1
dock_icon = Trash ᛏ
```

One letter fills the whole icon. More than one is typed beside each other, so `<>` or `:3` work, too.

## Something is wrong

- **A window has a rune instead of its icon.** It doesn't say which app it belongs to, or that app isn't in the app menu. It still works, but it can't be kept.
- **A new app isn't found.** Open the app menu once (`Super+Space`). RuneWM reads the list again then.
