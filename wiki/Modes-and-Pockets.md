[RuneWM](../README.md) › [Wiki](README.md) › **Modes and Pockets**

# Modes and Pockets

## Modes

A mode is another layer of shortcuts. While it's on, single keys can do things, without `Super`.

```
bind = super+r = mode resize
bind = [resize] repeat h = narrower
bind = [resize] repeat l = wider
bind = [resize] repeat j = taller
bind = [resize] repeat k = shorter
bind = [resize] enter = mode off
```

Press `Super+R`, then hold `L` until the window is wide enough, then `Esc`.

- `[resize]` in front of the keys means "only in this mode". The name can be any single word.
- The bar shows the name while the mode is on. Click it to leave.
- The usual shortcuts rest while a mode is on. The volume keys and their like always work.
- `Esc` always gets you out, even if you didn't write it down.
- Keys that aren't in the mode go to the app as always.

More than one key after another, like in Emacs or tmux? That's a mode that leaves itself:

```
bind = super+o = mode open
bind = [open] f = mode off then run firefox
bind = [open] m = mode off then run spotify
```

`mode off` has to come first. `run` takes the whole rest of the line for itself, so a `then` after it would be part of the command.

The frame can show the mode as well:

```
on = mode runewm msg do set accent $([ -n "$RUNEWM_MODE" ] && echo '#ff5555' || echo '#9fd8ff')
```

## Pockets

A window that comes when you call it and goes away when you're done. Other desktops say *scratchpad* or *dropdown terminal*.

```
bind = super+grave = pocket term kitty --title pocket
bind = super+shift+n = pocket notes obsidian
bind = super+y = pocket music spotify
```

`pocket`, a name, and a command.

1. The first time, the command runs, and its window floats in the middle.
2. Press it again: it's back in the pocket. The app keeps running.
3. Press it again: it comes to you, on whatever workspace you are.

If it's open but you're somewhere else, the shortcut gets you there instead of hiding it.

A size and a place come from a rule:

```
rule = title:pocket float size 100% 45% at 0% 0% frame=square title=off
```

And there's your dropdown terminal.

If you close the window for real, the next press starts the command again.
