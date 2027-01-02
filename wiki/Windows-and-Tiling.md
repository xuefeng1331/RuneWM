[RuneWM](../README.md) › [Wiki](README.md) › **Windows and Tiling**

# Windows and Tiling

## Two ways to work

**Window mode** on the page **Windows** is the first thing to decide:

| | |
| --- | --- |
| `window_mode = tiles` | like Hyprland. Windows share the screen, and a new one makes the others move over |
| `window_mode = free` | like Windows. They lie on top of each other, and a new one opens in front of all others |

You can change it at any time. All your windows come along. The part `window_mode` in [The Bar](The-Bar.md) is a button for it.

Only `free` has the three buttons for hide, make big and close in the title.

In both modes, a window in RuneWM is one of two things. A **tile** shares the screen with the others and never covers them. A **floating** window lies on top,
wherever you put it. `Super+Alt+Space` turns one into the other.

## Tiles

The first window takes everything. Each new one takes half of the tile you were in, along its longer side. So the screen fills up like this:

```
┌───────────────┐   ┌───────┬───────┐   ┌───────┬───────┐   ┌───────┬───────┐
│               │   │       │       │   │       │   2   │   │       │   2   │
│       1       │ → │   1   │   2   │ → │   1   ├───────┤ → │   1   ├───┬───┤
│               │   │       │       │   │       │   3   │   │       │ 3 │ 4 │
└───────────────┘   └───────┴───────┘   └───────┴───────┘   └───────┴───┴───┘
```

Close one, and its neighbor gets the room.

### Six layouts

That was `halves`, the usual one. `Super+G` goes through all of them, and so does a click on the part `tiling` of [The Bar](The-Bar.md):

| `tiling =` | |
| --- | --- |
| `halves` | each new window halves the last one |
| `main` | one big window, the others share the rest. `main_side` says where it is, `main_size` how big |
| `columns` | all beside each other |
| `rows` | all below each other |
| `grid` | as square as it gets |
| `tabs` | one at a time, with a row of tabs on top |

`Super+Shift+Enter` makes the window you're in the big one, or the first tab.

Tabs can be clicked, closed with the middle button, dragged out, and turned through with the wheel.

`Super+G` only changes the workspace you are on. Workspaces can also have a layout of their own from the start 🔨:

```
tiling = halves
workspace_tiling = 2 tabs
workspace_tiling = 5 columns
```

A lonely window doesn't need a frame, does it? `alone = close` takes away its gaps, `alone = bare` the frame as well.

| To | Do |
| --- | --- |
| give a tile more room | drag the edge between two tiles, or `Super` + right mouse button anywhere in it |
| put it somewhere else | drag its title and drop it on another tile. Near an edge of that tile it takes that side |
| put it beside all others | drag it to the edge of the screen |
| swap with a neighbor | `Super+Shift+arrows` |
| turn a split around | `Super+J`: from beside each other to below each other |

Want new tiles always on the right, or always below? That's **New windows open** on the page **Windows** (`new_tiles = right`).

When there is no room left to split, a new window floats. Nothing gets squeezed until you can't use it.

![Three tiles](images/tiles.webp)

## Floating windows

Move them by the title, or with `Super` + left mouse button anywhere. Resize them at the edges, or with `Super` + right mouse button.

- They **stick** to the edges of the screen and to each other when they get close. How strong that is: **Snap distance** on the page **Snapping**.
- `Super+C` puts one in the middle.
- `float_place` says where new ones open: in the `middle`, at the `mouse`, or where there is `room`.
- `float_size = 60` makes new ones as big as 60% of the screen. `0` is as big as the app wants.
- `drag_opacity = 70` 🔨 lets you see through a window while you carry it.
- `float_remember = on` opens an app where you closed it the last time, and as big. Dialogs always open over their window.
- `Super+T` keeps one over everything else, even when you click somewhere else.
- One that was dragged almost off the screen can always be grabbed again. Its title never leaves completely.

All windows floating, from the start: `window_mode = free`.

## Snapping

Drag a window to the edge of the screen. A picture shows where it will land, and it lands there when you let go.

| Drag it to | It gets |
| --- | --- |
| left or right edge | that half |
| top edge | all of it (maximized) |
| bottom edge | the lower half |
| a corner | that quarter |

Drag it away again and it has its old size back. With the keyboard it's `Super+Ctrl+Alt+arrows`.

Every one of these eight places can be another part of the screen. Four numbers: left, top, width, height, in percent 🔨. For three columns on a
wide monitor:

```
snap_left = 0 0 33 100
snap_right = 67 0 33 100
snap_bottom = 33 0 34 100
```

`off` takes a place away, `maximize` makes the window as big as possible.

![A window dragged to the left edge, and runes showing where it will land](images/snapping.webp)

## Dialogs, warnings and popups

They float in the middle of the window they belong to, and they **stay above it**. They follow it to other workspaces and hide when it hides. A
"Do you want to save?" can't end up behind the thing you want to save.

Windows that say they have a fixed size float as well, because they'd look silly as a tile. Picture-in-picture videos float on top by themselves.

## Full screen and maximized

`Super+F` is real full screen: no bar, no frame, no gaps. Animations and snow stop behind it, so a game gets the whole graphics card.
`Super+Shift+F`, or a double click on the title, makes the window as big as possible with the bar still there.

## The menu of a window

Right click a title, or the name of a window in the bar. Everything that can be done with a window is in there: hide it, make it big, keep it on top, send it to another workspace,
make it see-through, close it. **Force it to quit** asks first, because what isn't saved is gone then.

A title understands more than that, and you decide what: `title_double`, `title_middle`, `title_right` and `title_wheel`. For example, roll windows from workspace to workspace with the wheel:

```
title_middle = minimize
title_wheel = workspace
```

## Hiding

`Super+M` hides a window. Click it in the `Alt+Tab` list, or press `Super+Shift+M` to bring all of them back. `Super+D` shows the empty desktop, and
the same again brings everything back as it was.

## Workspaces

There are ten. The bar shows the first five, and more when there are windows on them. Click one, press `Super+1` to `Super+0`, or turn the wheel over the bar.
`Super+Tab` goes back to the one you were on before.

When you click a link in a chat, the browser comes to you or you go to the browser: a window that another app asks for is brought to the front, wherever it is. An app
can't do that out of nowhere, only right after you clicked or pressed something.

All others have to wait for you. A chat with a new message gets a `!` in its title and a mark in the dock, and the number of its workspace changes color in the bar. `Super+U` takes you there.
`urgent = off` if you'd rather have your peace.

## Apps that hang

`Super+Q` asks an app to close. `Super+Shift+Q` doesn't ask. Whatever you typed in there and didn't save is gone, so try the first one first.

A hanging app can't slow down the rest. The desktop doesn't wait for it, and you can still move it, hide it and close it.

If you use a window and its app doesn't react for ten seconds, its title says **Doesn't answer**. Try to close it then, and RuneWM asks whether you want to wait or force it to quit.
If the app comes back in the meantime, the question goes away by itself. `hang_after = 30` has more patience, and `hang_after = 0` never asks. Big games can take a long nap while they load.

## With the mouse, in short

| On | Left | Middle | Right | Wheel |
| --- | --- | --- | --- | --- |
| title | drag to move, twice to maximize | close | its menu | |
| edge | drag to resize | | | |
| window, with `Super` held | drag to move | | drag to resize | next or previous workspace |

## With the keyboard

| Setting | |
| --- | --- |
| `focus_edge` 🔨 | what happens after the last window on a side: `stop`, go `around`, or on to the next `workspace` |
| `mouse_along = on` | the pointer jumps to the window you pick |
| `new_focus = off` | new windows wait until you want them. You go on typing where you are |

Next: [Window Rules](Window-Rules.md) make single apps do all this by themselves.
