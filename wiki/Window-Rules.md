[RuneWM](../README.md) › [Wiki](README.md) › **Window Rules**

# Window Rules

Rules change what happens to some windows. First comes whose window it is, then what to do with it.

```
rule = app:mpv float top size 40% 40% at 58% 56%
rule = title:"my film" opacity 90
rule = app:kitty frame=double accent=#ff9ec4
```

## Whose

| Write | Fits |
| --- | --- |
| `app:mpv` | windows whose app has `mpv` in its name |
| `title:invoice` | windows with `invoice` in the title |
| `title:"my film"` | the same, with a space in it |
| `app:firefox title:video` | both have to fit |

Big or small letters don't matter, and a part of the name is enough.

**What is my app called?** Open it and ask:

```sh
runewm msg json | jq -r '.windows[] | "\(.app)   \(.title)"'
```

The page **Rules** in the settings is even easier: a new rule starts with the name of the window you were just in.

## What to do as it opens

| Write | Does |
| --- | --- |
| `float` | lies on top instead of being a tile |
| `tile` | is a tile, even if it would float otherwise |
| `size 800 600`, `size 50% 60%` | how big, in pixels or in parts of the screen |
| `at 100 100`, `at 10% 5%` | where |
| `top` | stays over everything else |
| `maximize`, `fullscreen` | what it says |
| `workspace 3` | opens there, and you go with it |
| `workspace 3 stay` | opens there, and you stay here |
| `opacity 90` | how solid, 20 to 100 |

`size`, `at` and `top` make it float without saying so.

These count when the window opens. After that you can move it wherever you want. When you change a rule, windows that are open already keep their place.

## A look of its own

Any of these with `=` and no spaces, for these windows only:

`theme`, `background`, `surface`, `raised`, `line`, `text`, `dim`, `accent`, `accent2`, `alert`, `frame`, `frame_text`, `border`, `radius`, `gaps`, `title`, `title_text`, `buttons`,
`button_text`, `buttons_side`, `darken`, `frame_colors`, `frame_colors_inactive`, `frame_spin`, `shadow`, `shadow_strength`, `shadow_color`, `behind`, `open`, `close`, `open_time`, `close_time`, `open_curve`, `close_curve`

A value with spaces needs quotes around all of it: `"frame_colors=#ff0000 #0000ff"`.

These change right away, for open windows too.

## Which one wins

All rules that fit count, from top to bottom. If two say something about the same thing, the later one wins. So write the general ones first:

```
rule = app:kitty opacity 90
rule = app:kitty title:music opacity 70 float
```

## Ideas

```
# a small player in the corner
rule = app:mpv float top size 30% 30% at 68% 66%

# chat has its own place and doesn't pull you there
rule = app:discord workspace 9 stay
rule = app:telegram workspace 9 stay

# games are full screen, and nothing gets in their way
rule = app:steam_app fullscreen workspace 10

# you can't see through videos and pictures
rule = app:gimp opacity 100
rule = app:chromium opacity 100

# a terminal that is a sticky note
rule = title:note float top size 420 300 at 72% 8% theme=paper frame=square title=off

# root is dangerous, so it looks like it
rule = title:root "frame_colors=#ff3030 #ff9000 45deg" border=4
```

Picture-in-picture videos float on top without any rule. If you don't want that: `rule = title:"picture in picture" tile`.
