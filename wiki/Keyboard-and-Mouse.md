[RuneWM](../README.md) › [Wiki](README.md) › **Keyboard and Mouse**

# Keyboard and Mouse

Pages **Keyboard** and **Mouse** in the settings.

## Layouts

```
keyboard = us
keyboard = us,de
keyboard = de(nodeadkeys)
```

More than one, with a comma, and the bar shows which one is on. Click it for the next one, or make a shortcut:

```
bind = super+ctrl+space = language next
```

The names are those of XKB. The list in the settings has all of them with their full names, so you can type "swiss" and find `ch`.

## Special keys

`keyboard_options` changes single keys. The list explains each one. The favorites:

| Write | Get |
| --- | --- |
| `caps:escape` | Caps Lock is Escape |
| `ctrl:nocaps` | Caps Lock is Ctrl |
| `caps:swapescape` | the two change places |
| `compose:ralt` | right Alt starts a combination: `"` then `o` is ö |
| `grp:alt_shift_toggle` | Alt+Shift goes to the next layout |

Several go together with a comma: `ctrl:nocaps,compose:ralt`.

## Typing Vietnamese, Chinese, Japanese

Install [Fcitx 5](https://fcitx-im.org) and what you need for your language:

```sh
sudo pacman -S fcitx5 fcitx5-configtool fcitx5-gtk fcitx5-qt fcitx5-bamboo        # Vietnamese
sudo pacman -S fcitx5 fcitx5-configtool fcitx5-gtk fcitx5-qt fcitx5-chinese-addons # Chinese
```

RuneWM sees that Fcitx is installed, starts it, and sets the variables apps need. You don't have to put anything into `/etc/environment`. If you did that for
another desktop, it doesn't hurt.

Open `fcitx5-configtool`, add your language, and switch with `Ctrl+Space`. The list of words appears right below the text you type. That also works in RuneWM's own fields: the settings, the search of the app menu, the new name of a file.

If you have your own `start =` lines in the file, Fcitx has to be one of them: `start = fcitx5 -d`. Your lines replace the usual ones.

## No mouse at all

Windows, workspaces, menus and settings all work with the keyboard, and `Super+B` brings the keys to [The Bar](The-Bar.md).

## Key repeat

`repeat_delay` is how long you hold a key until it repeats, in milliseconds. `repeat_rate` is how often per second. `200` and `50` feel quick.

## Mouse

| Setting | |
| --- | --- |
| `mouse_speed` | from -1 (slow) to 1 (fast) |
| `mouse_accel = off` | the pointer goes exactly as far as your hand. For games |
| `left_handed = on` | swaps the two buttons |
| `scroll_speed`, `natural_scroll` | how far one step of the wheel goes, and which way |
| `follow_mouse = off` | windows only become active when you click them. It's on page **Windows** |
| `scroll_button = middle` | hold that button and move the mouse to scroll. For trackballs |
| `middle_click = on` | left and right together are the middle one |

## Touchpad

Tapping is a click, two fingers scroll, and it rests while you type. All of that can be turned off. The touchpad has its own speed and its own switch for natural scrolling, so your mouse
can scroll one way and your touchpad the other.

`touchpad_drag_lock = on` lets you lift the finger for a moment while you drag something. `touchpad_scroll_with = edge` scrolls along the right edge, like in 2005.

What three and four fingers do: [Overview and Gestures](Overview-and-Gestures.md).

## Pointer

`cursor` is the theme and `cursor_size` how big. Animated ones work. The list has every theme in `~/.local/share/icons`, `~/.icons` and `/usr/share/icons`.
`cursor_hide = 5` hides it after five seconds without moving. It comes back when you touch the mouse.

**Lost it again?** `cursor_shake = 4`. Shake the mouse and the pointer is four times as big for a moment.

**The rune trail** leaves letters behind it:

```
cursor_trail = ❄ * ·
cursor_trail_way = fall
cursor_trail_time = 700
```

`fall`, `rise`, `burst` or `stay`. 🔨 `cursor_trail_size = 2` makes the letters twice as big, and `cursor_trail_colors` gives each letter the next color. Games and films don't get them.

## The magnifier

Hold `Super` and `Ctrl` and turn the wheel. The screen gets bigger around the pointer and follows it. `Super+=` and `Super+-` do the same, `Super+Backspace` goes back.

🔨 `zoom_step` is how much at a time, `zoom_most` where it ends. `zoom_sharp = on` shows real pixels, for people who count them.
A shortcut for exactly one size: `bind = super+z = zoom 3`. The same again and it's gone.

## The color picker

`Super+Shift+C`. A label next to the pointer says which color is under it, and a click copies it. `pick_as` says how: `#9fd8ff` (`hex`), without the # (`plain`), `rgb` or `hsl`. `Esc` if you changed your mind.

It takes the color of the app itself. The night light and a [screen shader](Shaders.md) don't change it.
