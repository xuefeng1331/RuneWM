[RuneWM](../README.md) › [Wiki](README.md) › **Keybindings**

# Keybindings

Every shortcut can be changed, on the page **Shortcuts** of the settings or in the file. The tables here come straight from the source code.

## The usual ones

### Programs

| Press | To |
|---|---|
| `Super+Enter` | open the terminal |
| `Super+Grave` | a terminal out of its [pocket](Modes-and-Pockets.md), and back. The key is the one above Tab |
| `Super+W` | open the browser |
| `Super+E` | open the file manager |
| `Super+Space` | start any app |
| `Alt+Tab` | pick a window |
| `Super+B` | use the bar with the arrow keys |
| `Super+A` | the control center, see [Control Center](Control-Center.md) |
| `Super+comma` | open the settings |
| `Super+L` | lock the screen |
| `Super+V` | everything you copied before, see [Menus](Menus.md) |
| `Super+O` | all workspaces at once, see [Overview and Gestures](Overview-and-Gestures.md) |
| `Ctrl+Alt+Delete` | power menu |
| `Super+Ctrl+Shift+B` | start the graphics again, if there is garbage on the screen |
| `Ctrl+Alt+Backspace` | leave RuneWM at once |
| `Super+Ctrl+1` to `9` | what is in the [Dock](Dock.md), from the left |

### Windows

| Press | To |
|---|---|
| `Super+Q` | close |
| `Super+Shift+Q`, `Super+Alt+Escape` | force it to quit, for apps that hang |
| `Super+F` | full screen |
| `Super+Shift+F` | as big as possible, with the bar still there |
| `Super+Alt+Space` | float, or tile again |
| `Super+T` | keep it on top of everything, or stop that |
| `Super+C` | put a floating window in the middle |
| `Super+J` | turn the split: beside each other, or below each other |
| `Super+G`, `Super+Shift+G` | next or previous layout for the tiles |
| `Super+Shift+Enter` | make it the big window, or the first tab |
| `Super+M` | hide (minimize) |
| `Super+Shift+M` | bring all hidden windows back |
| `Super+D` | show the desktop, and again to get everything back |

### Moving around

| Press | To |
|---|---|
| `Super+←`, `Super+→`, `Super+↑`, `Super+↓` | go to the window on that side |
| `Super+H`, `Super+N`, `Super+K` | left, down and up, for people who don't want to reach for the arrows. (`L` locks.) |
| `Super+Shift+←`, `Super+Shift+→`, `Super+Shift+↑`, `Super+Shift+↓` | move the window to that side |
| `Super+Ctrl+Alt+←`, `Super+Ctrl+Alt+→`, `Super+Ctrl+Alt+↑`, `Super+Ctrl+Alt+↓` | put the window on that edge of the screen |

### Workspaces

| Press | To |
|---|---|
| `Super+Tab` | back to the workspace you came from |
| `Super+U` | to the window that wants you |
| `Super+Shift+PageUp`, `Super+Shift+PageDown` | take the window to the previous or next one |
| `Super+wheel up`, `Super+wheel down` | previous or next workspace |
| `Super+1` to `0` | go to that workspace. `0` is the tenth |
| `Super+Shift+1` to `0` | take the window there, and go with it |
| `Super+Alt+1` to `0` | send the window there, and stay here |

### Pictures of the screen

| Press | To |
|---|---|
| `Print`, `Super+Shift+S` | a part of it: draw a box with the mouse |
| `Shift+Print` | all of it |
| `Ctrl+Print` | the window |

### Seeing better

| Press | To |
|---|---|
| `Super+Ctrl+wheel up`, `Super+Ctrl+wheel down` | magnify the screen around the pointer |
| `Super+=`, `Super+-` | the same with keys |
| `Super+Backspace` | back to normal |
| `Super+Shift+C` | pick a color from the screen, see [Keyboard and Mouse](Keyboard-and-Mouse.md) |

### Mouse

| Press | To |
|---|---|
| `Super+Click` | hold and drag anywhere in a window to move it |
| `Super+right click` | hold and drag to resize it, at the corner that is closest |

### Keys with pictures on them

| Press | To |
|---|---|
| `Volume up`, `Volume down` | 5 % louder or quieter |
| `Mute` | sound on or off |
| `Microphone mute` | microphone on or off |
| `Brightness up`, `Brightness down` | 5 % brighter or darker |
| `Play`, `Pause` | play or pause |
| `Next`, `Previous` | next or previous song |
| `Stop` | stop the music |

## Changing them

**In the settings:** page **Shortcuts**, go to a line, press `Enter`, then press the new keys. `Delete` takes a shortcut away. New keys that did something
else before now do this, and a message says what they did.

**In the file:** `bind = keys = what to do`

```
bind = super+g = run steam
bind = super+shift+enter = run kitty --class float
bind = super+f8 = set snow toggle
bind = super+q =
```

The last line has nothing after the `=`, and that takes a shortcut away. A shortcut with the same keys as one from above replaces it.
All the others stay, so you never have to copy the whole list.

### How to write keys

- **Held down:** `super` (also `win` or `logo`), `ctrl`, `alt`, `shift`. Put them together with `+`, in any order.
- **Letters and digits** are themselves. Other keys have their XKB names: `space`, `tab`, `minus`, `f5`, `home`, `kp_1`. Big or small letters don't matter.
  `wev` shows you the name of any key.
- **Short names:** `enter`, `esc`, `pageup`, `pagedown`, `volumeup`, `volumedown`, `brightnessup`, `brightnessdown`, `mute`, `micmute`, `play`, `pause`, `next`, `previous`, `stop`.
- **Mouse:** `click`, `rightclick`, `middleclick`, `scrollup`, `scrolldown`, `mouseback`, `mouseforward`, `mouse6`, `mouse7`, `mouse8`. The first five need `super`, `ctrl`,
  `alt` or `shift` with them, or you couldn't click on anything any more.

### Words in front of the keys

| Word | Then the shortcut |
|---|---|
| `release` | waits until you let go. `release super` is the Super key alone, pressed and let go without anything else |
| `repeat` | goes on while you hold the keys |
| `locked` | also works on the lock screen. Careful what you put there |
| `[name]` | only works in that mode, see [Modes and Pockets](Modes-and-Pockets.md) |

```
bind = release super = apps
bind = repeat super+ctrl+right = wider 2
bind = locked super+f12 = run systemctl suspend
```

The first line makes the Super key open the app menu, like on other desktops.

## Everything a shortcut can do

| Write | It does |
|---|---|
| `run COMMAND` | Run any command, as you would in a terminal |
| `set KEY VALUE` | Change any setting, see below |
| `workspace 3` | Go to a workspace, 1 to 10 |
| `take 3` | Take the window to a workspace and go with it |
| `send 3` | Send the window to a workspace and stay |
| `focus left` | Go to the window on that side: `left`, `right`, `up`, `down` |
| `push left` | Move the window to that side |
| `snap left` | Put the window where it would land at that edge: `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright` |
| `volume +5` | Louder or quieter, in percent |
| `zoom 4` | Magnify the screen so many times. The same again stops it |
| `tiling columns` | A layout for the tiles of this workspace: `halves`, `main`, `columns`, `rows`, `grid`, `tabs` |
| `settings Bar` | Open the settings on that page. The same again closes them |
| `look NAME` | Put on a whole look, see [Looks](Looks.md) |
| `look save NAME` | Keep the look you have now under a name |
| `show 7` | Go to the window with that number, as `runewm msg json` has it |
| `mode NAME` | Switch to another layer of shortcuts, see [Modes and Pockets](Modes-and-Pockets.md) |
| `pocket NAME COMMAND` | Take a window out of its pocket or put it back, see [Modes and Pockets](Modes-and-Pockets.md) |
| `terminal` | Open the terminal |
| `files` | Open the file manager |
| `browser` | Open the browser |
| `apps` | Show all apps |
| `windows` | Switch between windows |
| `clipboard` | What you copied before |
| `settings` | Open the settings |
| `settings wallpaper` | Choose a wallpaper |
| `settings looks` | Choose a look |
| `control` | Open the control center |
| `awake` | Stay awake: no lock and no dark screen, on or off |
| `dock` | Show the dock if it hides, or hide it again |
| `timer` | Start the timer, or stop it |
| `timer reset` | Wind the timer up again |
| `bar` | Walk along the bar with the arrow keys |
| `power` | Lock, sleep or shut down |
| `lock` | Lock the screen |
| `close` | Close the window |
| `kill` | Force the window to quit |
| `fullscreen` | Fullscreen |
| `maximize` | Make the window as big as possible |
| `minimize` | Hide the window |
| `restore` | Bring hidden windows back |
| `desktop` | Show the desktop |
| `overview` | Show all workspaces at once |
| `zoom in` | Magnify the screen |
| `zoom out` | Magnify it less |
| `zoom off` | Stop magnifying |
| `pick color` | Copy a color from the screen |
| `screen off` | Turn the screen off until you come back |
| `float` | Float the window, or tile it again |
| `flip` | Tiles beside or below each other |
| `tiling next` | Next layout for the tiles |
| `tiling previous` | The layout before this one |
| `promote` | Make this the first tile |
| `focus next` | Go to the next window |
| `focus previous` | Go to the window before |
| `top` | Keep the window on top |
| `center` | Put the window in the middle |
| `drag` | Move the window under the mouse |
| `stretch` | Resize the window under the mouse |
| `wider`, `wider 10` | Make the window wider, by 4 letters or by as many as you say (1 to 100) |
| `narrower`, `narrower 10` | Make the window narrower, by 4 letters or by as many as you say (1 to 100) |
| `taller`, `taller 10` | Make the window taller, by 4 letters or by as many as you say (1 to 100) |
| `shorter`, `shorter 10` | Make the window shorter, by 4 letters or by as many as you say (1 to 100) |
| `workspace back` | Go to the workspace before this one |
| `workspace urgent` | Go to the window that wants you |
| `workspace next` | Next workspace |
| `workspace previous` | Previous workspace |
| `take next` | Take the window to the next workspace |
| `take previous` | Take the window to the previous workspace |
| `screenshot` | Picture of a part of the screen |
| `screenshot screen` | Picture of the whole screen |
| `screenshot window` | Picture of the window |
| `mute` | Sound on or off |
| `mic` | Microphone on or off |
| `player play-pause` | Play or pause the music |
| `player next` | Next song |
| `player previous` | Previous song |
| `player stop` | Stop the music |
| `language next` | Next keyboard layout |
| `language previous` | Previous keyboard layout |
| `mode off` | Back to the usual shortcuts |
| `look next` | The next whole look |
| `look back` | The look before this one |
| `wallpaper` | Next wallpaper of the folder |
| `wallpaper previous` | The wallpaper before this one |
| `wallpaper random` | Any other wallpaper of the folder |
| `notes dismiss` | Close the newest notification |
| `notes clear` | Close all notifications |
| `notes click` | Do what the newest notification is about |
| `notes list` | Show the notifications you missed |
| `quiet` | Do not disturb, on or off |
| `graphics` | Start the graphics again |
| `quit` | Quit RuneWM |
| `user` | Let somebody else log in |

### Settings from a shortcut

`set` changes every setting in the [Settings Reference](Settings-Reference.md), and it's saved like in the settings window.

```
bind = super+f1 = set theme sakura
bind = super+f2 = set gaps +4
bind = super+f3 = set gaps -4
bind = super+f4 = set bar_style slim
bind = super+f5 = set animations toggle
```

- a value: just that value
- `+4` and `-4`: more or less, for numbers
- `toggle`: on or off

### More than one thing

Put `then` between them:

```
bind = super+f9 = set bar off then set gaps 0 then set shadow 0
bind = super+shift+n = workspace 5 then run obsidian
```

`run` and `pocket` take the rest of the line for themselves, so they come last.
