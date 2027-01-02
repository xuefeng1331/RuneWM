[RuneWM](../README.md) › [Wiki](README.md) › **Scripting**

# Scripting

Everything you can do with a shortcut, a script can do too. And a script can find out what's going on.

## runewm msg

```sh
runewm msg do workspace 3
runewm msg do set theme sakura
runewm msg do snap left
```

| Command | Does |
| --- | --- |
| `do ACTION` | anything a shortcut can do: [the whole list](Keybindings.md#everything-a-shortcut-can-do) |
| `get KEY` | what a setting is now |
| `json` | everything there is to know, as JSON |
| `exec COMMAND` | starts a program from RuneWM, with all its variables |
| `events` | tells what happens, line by line, until you stop it |
| `screenshot FILE` | a picture of the screen as PPM |
| `state` | like `json`, for people and for the tests. It can change at any time, so don't build on it |
| `quit` | ends RuneWM |

If something is wrong, it says so and ends with a number that isn't 0. `do set` with a value that can't be shows the message on the screen instead.

It finds RuneWM through `WAYLAND_DISPLAY`, so it works in every terminal that runs in RuneWM. From somewhere else:

```sh
WAYLAND_DISPLAY=wayland-1 runewm msg json
```

## json

```json
{
  "version": "0.1.0",
  "screen": {"width": 1920, "height": 1080, "scale": 1},
  "workspace": 1,
  "focus": 1,
  "mode": "",
  "locked": false,
  "theme": "yuki",
  "windows": [
    {"id": 1, "app": "kitty", "title": "~", "workspace": 1,
     "floating": true, "maximized": false, "fullscreen": false, "minimized": false, "top": false, "urgent": false, "stuck": false,
     "x": 240, "y": 160, "width": 1440, "height": 780, "visible": true, "focused": true, "pocket": null}
  ]
}
```

`focus` is the `id` of the active window, or `null`.

```sh
# titles on this workspace
runewm msg json | jq -r '.workspace as $w | .windows[] | select(.workspace == $w) | .title'

# is anything full screen?
runewm msg json | jq -e 'any(.windows[]; .fullscreen and .visible)' && echo yes
```

## Events

```sh
$ runewm msg events
{"event":"open","workspace":1,"mode":"","window":{"id":1,"app":"kitty","title":"~", …}}
{"event":"focus","workspace":1,"mode":"","window":{"id":1,"app":"kitty","title":"~", …}}
{"event":"workspace","workspace":2,"mode":""}
```

| Event | When |
| --- | --- |
| `open`, `close` | a window opens or closes |
| `focus` | another window is active, or none |
| `title` | a title changes |
| `state` | a window floats, is maximized, full screen, hidden or on top, wants you or doesn't answer, or stops being that |
| `urgent` | a window wants you to look at it |
| `move` | a window goes to another workspace |
| `workspace` | you go to another workspace |
| `mode` | a [mode](Modes-and-Pockets.md) starts or ends |
| `lock`, `unlock` | the screen |
| `screen` | another resolution, scale or rotation |
| `settings` | some setting changed |
| `share` | somebody starts or stops watching your screen |
| `notification` | a notification comes. It says which app and what the title is |
| `timer` | the [timer](Desktop-Icons-and-Widgets.md#the-timer) is over, or its break |
| `quit` | RuneWM ends |

`window` is there when it's about a window.

## Without a script

For small things, one line in the config is enough: `on`, an event, a command.

```
on = open notify-send "$RUNEWM_APP" "$RUNEWM_TITLE"
on = lock playerctl pause
on = share runewm msg do set quiet on
```

The command gets these variables:

`RUNEWM_EVENT`, `RUNEWM_WINDOW` (the id), `RUNEWM_APP`, `RUNEWM_TITLE`, `RUNEWM_WORKSPACE`, `RUNEWM_MODE`

**Put them in quotes, always:** `"$RUNEWM_TITLE"`. A website can choose its own title, and you don't want it to choose your commands as well.

At most 20 of these start in a second. If two of them set each other off forever, your PC won't melt.

## Examples

A light theme during the day doesn't need a script any more, that's `night_theme` in [Themes and Colors](Themes-and-Colors.md).

**Another look every morning**

```sh
#!/bin/sh
# start = ~/bin/surprise
runewm msg do look "$(command ls ~/.config/runewm/looks | shuf -n1)"
```

**Another wallpaper on every workspace**

```sh
#!/bin/sh
# start = ~/bin/papers
runewm msg events | jq --unbuffered -r 'select(.event == "workspace") | .workspace' | while read -r w; do
    case $w in
        1) p=mountains ;; 2) p=stars ;; *) p=runes ;;
    esac
    runewm msg do set wallpaper "$p"
done
```

**Workspaces for your own bar**, one line each time something changes:

```sh
#!/bin/sh
show() { runewm msg json | jq -c '{now: .workspace, used: [.windows[].workspace] | unique}'; }
show
runewm msg events | while read -r _; do show; done
```

`do set` writes to your config, like the settings window does. A script that changes something every second also writes to your disk every second. Be nice to it.

## Without jq and sh

The socket is `$XDG_RUNTIME_DIR/runewm-$WAYLAND_DISPLAY.sock`. Connect, write one line, read the answer until it ends. That's all `runewm msg` does.

```python
import json, os, socket

def ask(line):
    s = socket.socket(socket.AF_UNIX)
    s.connect(f"{os.environ['XDG_RUNTIME_DIR']}/runewm-{os.environ['WAYLAND_DISPLAY']}.sock")
    s.sendall(line.encode() + b"\n")
    return b"".join(iter(lambda: s.recv(65536), b"")).decode()

print(json.loads(ask("json"))["theme"])
```

An answer that starts with `error: ` is one.
