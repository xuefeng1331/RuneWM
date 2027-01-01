[RuneWM](../README.md) › [Wiki](README.md) › **Wallpaper and Snow**

# Wallpaper and Snow

Page **Wallpaper** in the settings.

## The ones that are there

| `wallpaper =` | |
| --- | --- |
| `mountains` | mountains, a forest and a moon |
| `aurora` | northern lights over a dark forest. They wave |
| `ocean` | the sea and the moon. The waves roll |
| `yggdrasil` | the tree that holds the nine worlds |
| `stars` | a night sky with a galaxy in it |
| `runes` | columns of runes. They rain |
| `plain` | nothing, only the background color |

They're drawn in the colors of your theme, for the size of your screen. They aren't pictures, so they are always sharp.

Some of them move. `wallpaper_moves = off` keeps them still, `wallpaper_speed` makes them faster or slower, and `wallpaper_dim = 40` makes them darker so that everything in front is easier to read.
They stop while nobody can see them. `wallpaper_size = 2` draws with bigger letters.

## Your own picture

At first there are none on the page **Wallpaper**, and that's on purpose: RuneWM doesn't go through your files. You say what it may show.

- **Add pictures** opens a window where you pick some. Click as many as you like, then press the button at the top.
- **Add a folder** takes all pictures in one, also the ones in the folders inside it. You can add as many as you like.

They show up as small ones, and a click puts one on. The cross takes one out of the list. The file itself stays where it is.

Or in the file:

```
wallpaper = ~/Pictures/cat.jpg
picture = ~/Pictures/cat.jpg
picture = ~/Downloads/moon.png
picture_folder = ~/Wallpapers
picture_folder = /mnt/photos
```

If one of them is on a disk that isn't plugged in, nothing happens. Its pictures are back when the disk is.

RuneWM reads almost everything: PNG, JPEG, WebP, AVIF, HEIC, JPEG XL, GIF, BMP, TIFF, SVG, TGA, ICO, QOI, JPEG 2000, EXR, PSD and the raw files of many cameras. It needs `imagemagick` for that. A picture that moves stands still and shows its first moment.

## Letters or a picture

**Show pictures as** has two choices, and you can go back and forth as often as you like:

| `wallpaper_as =` | |
| --- | --- |
| `letters` | the picture is painted with letters, each in the color of its place. ASCII art, so to say |
| `picture` | the picture as it is |

`wallpaper_letters` are the letters it's painted with, from the darkest place to the brightest:

| Write | Looks |
| --- | --- |
| `" .:-=+*#%@"` | the classic |
| `" ░▒▓█"` | like an old game |
| `" 01"` | like a film about hackers |
| `" ᛁᛚᚱᚺᛟ"` | carved |

The quotes are there because of the space in front. A space means that dark places stay empty.

**Which pictures work?** The ones with big shapes and strong light: a face, a mountain, a building at night. A photo of a crowd becomes noise.

## Bigger or smaller than your screen

| `wallpaper_fit =` | |
| --- | --- |
| `fill` | scales it until the screen is full. What's too much is cut off |
| `fit` | scales it until all of it shows. The rest is the background color |
| `stretch` | pulls it into the shape of the screen. Faces get funny |
| `center` | as big as it is, in the middle |
| `tile` | as big as it is, side by side like tiles |

| Setting | |
| --- | --- |
| `wallpaper_keep` | what isn't cut off: `center`, `top`, `bottom`, `left`, `right` |
| `wallpaper_colors` | `own`, `gray`, or `theme`. The last one paints any picture in the colors of your theme, and suddenly everything fits together |

## Taking turns

```
wallpaper_folder = ~/Pictures/Wallpapers
wallpaper_every = 30
wallpaper_order = random
```

A new one every 30 minutes. `runewm msg do wallpaper` doesn't wait, and neither does `wallpaper previous` or `wallpaper random`. They work in shortcuts, too.

The new one is written over the old one, letter by letter. `wallpaper_change` and `wallpaper_from` know other ways, the same as in [Animations](Animations.md).

One for the day and one for the night is on the page **Theme**, see [Themes and Colors](Themes-and-Colors.md).

## Your own text art

A file that ends in `.txt`:

```
wallpaper = ~/art/dragon.txt
```

It's put in the middle of the screen, colored from `accent` to `accent2`. Lines that are too long for the screen are cut. On a 1920x1080 screen there is room for 192 letters in 54 lines.

Make one from a picture with `jp2a --width=120 cat.jpg > cat.txt`, or from words with `figlet -f slant hello > hello.txt`.

## The sign in the corner

```
signature = 雪風
```

Your name or whatever you like. The settings call it *Sigil*. Empty is nothing.

It can also know things: `{user}`, `{host}`, `{up}`, and the codes of the clock. `signature = {user}@{host}` or `signature = %H:%M`, and you have the biggest clock of the house.

`signature_place` puts it somewhere else, `signature_size = 4` makes it big, and `signature_colors = #ff9ec4 #9fd8ff` runs from the first color to the second.

## Snow

```
snow = on
snow_letters = ❄ · * ·
snow_amount = 80
snow_speed = 1
```

`snow_letters` are separated by spaces. The first ones are far away, small steps and quiet colors, the last ones are close, brighter and faster. Put the same one in twice and there are more of it.

| Weather | |
| --- | --- |
| rain | `snow_letters = ╷ │ ╵ ·` with `snow_speed = 6` |
| petals | `snow_letters = ✿ ❀ · ·` with `snow_speed = 0.6` |
| that film again | `snow_letters = 0 1` with `snow_speed = 3` |
| bubbles | `snow_letters = ° o O` with `snow_way = up` |
| a storm | `snow_wind = 250` with `snow_speed = 3` |
| sparks | `snow_letters = · *` with `snow_way = up` and `snow_colors = #ffb347 #ff5f5f` |

`snow_depth = 1` lets it stay on top of your windows. Move the window and it falls off. Yes, really.

It only falls on the wallpaper, not over your windows (`snow_over = on` if you want that), and it stops while nobody can see it. [Performance](Performance.md) says what it costs.
