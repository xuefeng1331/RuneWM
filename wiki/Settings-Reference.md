[RuneWM](../README.md) › [Wiki](README.md) › **Settings Reference**

# Settings Reference

Every setting there is, page by page, as the [settings window](The-Settings-Window.md) has them. This page is made from the source code by a script,
so if it's wrong, the source code is wrong, and that would be a bigger problem.

**How to use it:** write `key = value` into `~/.config/runewm/config` and save. It shows right away. More about the file itself: [Configuration Files](Configuration-Files.md).

- **Usual** is what you get when the line isn't in your file.
- 🔨 marks what only shows in the settings window while **Runesmith** is on. In the file it always works.
- 🪟 marks what can also be set for single windows, see [Window Rules](Window-Rules.md).


## Looks


### What a look may change

| Key | What it does | Values | Usual |
|---|---|---|---|
| `look_colors` | **Looks change the colors.** The theme, and the letters things are made of as they appear. | `on` or `off` | `on` |
| `look_wallpaper` | **Looks change the wallpaper.** Off keeps your picture, whatever you put on. | `on` or `off` | `on` |
| `look_snow` | **Looks change the snow.** If it snows, and what falls. | `on` or `off` | `on` |
| `look_sigil` | **Looks change the sigil.** Off keeps your name or your sign on the wallpaper. | `on` or `off` | `off` |
| `look_desktop` | **Looks change icons and widgets.** How they look; their size is always yours. | `on` or `off` | `on` |
| `look_windows` | **Looks change windows.** Frames, titles, buttons, shadows and gaps. | `on` or `off` | `on` |
| `look_animations` | **Looks change animations.** How things come, go and move. | `on` or `off` | `on` |
| `look_bar` | **Looks change the bar.** Its style and place, not the parts that are in it. | `on` or `off` | `on` |
| `look_menus` | **Looks change menus.** The app menu, the power menu and the list of windows. | `on` or `off` | `on` |

## Theme


### Theme

| Key | What it does | Values | Usual |
|---|---|---|---|
| `theme` 🪟 | **Theme.** All colors of the desktop at once. A theme of yours is a file in the folder themes beside this one, with colors like the ones below. | the name of a theme | `yuki` |
| `font` | **Font.** For everything that RuneWM writes itself. A font where all letters are equally wide. | the name of a font | *JetBrains Mono* |
| `signs` | **Small icons are.** In the bar, the menus, the settings and everywhere else. | `symbols`, `letters` | `symbols` |
| `sign` 🔨 | **Other small icons.** The name of one, and one or two letters for it. Such as `sign = bell ♪`. | can be there many times | *nothing* |
| `letters` | **Runeset.** The letters that windows and menus are made of as they appear. Ideas: `01`, `雪風月花`, `▖▗▘▝▚▞`, `+-*/=<>`, `·•●○◦`, `♠♥♦♣`. | anything you type | *ᚠᚢᚦᚨᚱᚲ, the runes* |

### Day and night

| Key | What it does | Values | Usual |
|---|---|---|---|
| `night_theme` | **Theme at night.** Takes turns with the theme above, by the clock. | the name of a theme | *the same* |
| `night_wallpaper` | **Wallpaper at night.** Takes turns with the wallpaper of the day. | one of the drawings (see [Wallpaper and Snow](Wallpaper-and-Snow.md)), or a file | *the same* |
| `night_hours` | **Night is.** When the night begins and ends. Ideas: `19:00-07:00`, `18:00-06:00`, `22:00-08:00`. Only counts while `night_theme` is set or `night_wallpaper` is set. | anything you type | `19:00-07:00` |

### All colors at once

| Key | What it does | Values | Usual |
|---|---|---|---|
| `theme_match` | **Match the wallpaper.** The accent becomes the main color of your picture. Only counts while `wallpaper` is not `mountains` or `aurora` or `ocean` or `yggdrasil` or `stars` or `runes` or `plain`. | `on` or `off` | `off` |
| `theme_hue` | **Turn the colors.** Around the color wheel; warnings stay red. | -180 to 180 °; 0 means normal | `0` |
| `theme_strength` | **Strength of the colors.** 0% is grey, 100% is as the theme has them. | 0 to 200 percent | `100` |
| `theme_contrast` | **Contrast.** More makes text stand out from what is behind it. | -50 to 50 percent; 0 means normal | `0` |

### Colors

| Key | What it does | Values | Usual |
|---|---|---|---|
| `accent` 🪟 | **Accent.** The active window, buttons and everything that is marked. Your own colors, on top of the theme. | a color such as `#9fd8ff` | `#9fd8ff` |
| `accent2` 🪟 | **Second accent.** The other end of color blends. | a color such as `#9fd8ff` | `#5f9bff` |
| `background` 🪟 | **Background.** The wallpaper behind the letters. | a color such as `#9fd8ff` | `#0b0e14` |
| `surface` 🪟 | **Panels.** The bar, menus and notifications. | a color such as `#9fd8ff` | `#131a27` |
| `raised` 🔨 🪟 | **Buttons.** Whatever lies on top of a panel. | a color such as `#9fd8ff` | `#22304a` |
| `line` 🔨 🪟 | **Lines.** Frames of windows that are not active. | a color such as `#9fd8ff` | `#34435e` |
| `text` 🪟 | **Text.** Everything there is to read. | a color such as `#9fd8ff` | `#d6e0ee` |
| `dim` 🔨 🪟 | **Quiet text.** What is less important. | a color such as `#9fd8ff` | `#75849f` |
| `alert` 🔨 🪟 | **Alert.** Warnings, and the button that closes a window. | a color such as `#9fd8ff` | `#ff9a76` |

## Wallpaper


### Wallpaper

| Key | What it does | Values | Usual |
|---|---|---|---|
| `wallpaper` | **Wallpaper.** A drawing made of letters, or a picture of yours. Mountains, aurora, ocean, yggdrasil, stars, runes, plain, a picture file (needs ImageMagick), or your own art in a .txt file. | one of the drawings (see [Wallpaper and Snow](Wallpaper-and-Snow.md)), or a file | `mountains` |
| `wallpaper_as` | **Show pictures as.** ASCII art made of colored letters, or the picture as it is. | `letters`, `picture` | `letters` |
| `wallpaper_letters` | **Letters of the picture.** From the darkest place to the brightest. Ideas: ` .:-=+*#%@`, ` ░▒▓█`, ` .oO0@`, ` 01`, ` ᛁᛚᚱᚺᛟ`. Only counts while `wallpaper` is not `mountains` or `aurora` or `ocean` or `yggdrasil` or `stars` or `runes` or `plain` and `wallpaper_as` is `letters`. | anything you type | `" .:-=+*#%@"` |
| `wallpaper_size` | **Size of its letters.** Small letters show more of a picture, big ones look bolder. Only counts while `wallpaper` is `mountains` or `aurora` or `ocean` or `yggdrasil` or `stars` or `runes` or `plain` or `wallpaper_as` is `letters`. | 0.5 to 8 times | `1` |
| `wallpaper_fit` | **Size on the screen.** What happens if a picture isn't as big as the screen. Only counts while `wallpaper` is not `mountains` or `aurora` or `ocean` or `yggdrasil` or `stars` or `runes` or `plain`. | `fill`, `fit`, `stretch`, `center`, `tile` | `fill` |
| `wallpaper_keep` | **Keep in view.** The part of a picture that is never cut off. Only counts while `wallpaper` is not `mountains` or `aurora` or `ocean` or `yggdrasil` or `stars` or `runes` or `plain`. | `center`, `top`, `bottom`, `left`, `right` | `center` |
| `wallpaper_colors` | **Colors of the picture.** Theme paints it in the colors of your theme. Only counts while `wallpaper` is not `mountains` or `aurora` or `ocean` or `yggdrasil` or `stars` or `runes` or `plain`. | `own`, `theme`, `gray` | `own` |
| `wallpaper_dim` | **Darker.** Makes everything in front of it easier to read. | 0 to 100 percent | `0` |
| `wallpaper_moves` | **It moves.** Waves roll, the aurora waves and runes rain. Only counts while `wallpaper` is `runes` or `ocean` or `aurora` and `animations` is `on` and `calm` is `off`. | `on` or `off` | `on` |
| `wallpaper_speed` | **How fast it moves.** 2 is twice as fast. Only counts while `wallpaper` is `runes` or `ocean` or `aurora` and `animations` is `on` and `calm` is `off` and `wallpaper_moves` is `on`. | 0.1 to 10 times | `1` |

### Folders with pictures

| Key | What it does | Values | Usual |
|---|---|---|---|
| `picture_folder` | **Another folder with pictures.** All kinds of pictures in here can be your wallpaper. A path such as ~/Wallpapers, once for each folder. | can be there many times | *nothing* |

### Taking turns

| Key | What it does | Values | Usual |
|---|---|---|---|
| `wallpaper_folder` | **Folder to change through.** The wallpaper goes through the pictures in here. A path such as ~/Pictures/Wallpapers. | a command | *none* |
| `wallpaper_every` | **Next wallpaper after.** How long each picture of the folder stays. Only counts while `wallpaper_folder` is set. | 0 to 1440 minutes; 0 means never | `0` |
| `wallpaper_order` | **Order.** Which picture of the folder is next. Only counts while `wallpaper_folder` is set. | `name`, `random` | `name` |

### When it changes

| Key | What it does | Values | Usual |
|---|---|---|---|
| `wallpaper_change` | **The new one comes with.** Runecast writes it over the old one. Only counts while `animations` is `on` and `calm` is `off`. | `runes`, `unroll`, `glitch`, `slide`, `fade`, `off` | `runes` |
| `wallpaper_from` | **It comes from.** Auto is the middle of the screen. Only counts while `animations` is `on` and `calm` is `off` and `wallpaper_change` is not `fade` or `off`. | `auto`, `center`, `edges`, `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright`, `doors`, `curtain`, `pointer`, `random` | `auto` |
| `wallpaper_time` 🔨 | **Time to change.** 1000 ms are one second. Only counts while `animations` is `on` and `calm` is `off`. | 0 to 10000 milliseconds | `1200` |

### Sigil

| Key | What it does | Values | Usual |
|---|---|---|---|
| `signature` | **Sigil.** Your name, your sign, or a clock, on the wallpaper. Knows {user}, {host}, {up} and the codes of a clock. Ideas: `{user}`, `{user}@{host}`, `%H:%M`, `%A`, `ᛉ {user} ᛉ`. | anything you type | `雪風` |
| `signature_place` | **Place.** Where on the wallpaper it is. A corner or a side, or percent from the left and the top such as 20,75. Ideas: `topleft`, `top`, `topright`, `left`, `middle`, `right`. Only counts while `signature` is set. | anything you type | `bottomright` |
| `signature_size` | **Size.** 1 is as big as normal text. Only counts while `signature` is set. | 1 to 12 times | `1` |
| `signature_colors` | **Colors.** One or more, from its first letter to its last. Only counts while `signature` is set. | text | *the accent color* |

### Snow

| Key | What it does | Values | Usual |
|---|---|---|---|
| `snow` | **Falling snow.** It snows letters on the wallpaper. | `on` or `off` | `on` |
| `snow_letters` | **Snowflakes.** What falls, with a space after each. Ideas: `· + *`, `❄ * ·`, `✿ ❀ ·`, `0 1`, `ᚠ ᚱ ᛟ`, `♥ ♡ ·`. Only counts while `snow` is `on`. | anything you type | `· + *` |
| `snow_amount` | **Number of snowflakes.** On the screen at the same time. Only counts while `snow` is `on`. | 0 to 400 | `80` |
| `snow_speed` | **Snow speed.** 2 falls twice as fast. Only counts while `snow` is `on`. | 0.1 to 10 times | `1` |
| `snow_size` | **Size of the snowflakes.** 1 is as big as normal text. Only counts while `snow` is `on`. | 0.5 to 6 times | `1` |
| `snow_wind` | **Wind.** Below 0 it blows to the left. Only counts while `snow` is `on`. | -400 to 400 px/s; 0 means none | `0` |
| `snow_way` | **It falls.** Up looks like sparks or bubbles. Only counts while `snow` is `on`. | `down`, `up` | `down` |
| `snow_colors` | **Colors of the snow.** One or more, each flake takes one. Only counts while `snow` is `on`. | text | *the color of the text* |
| `snow_depth` | **Snow stays on windows.** How deep, in letters; it falls off when the window moves. Only counts while `snow` is `on`. | 0 to 3; 0 means no | `0` |
| `snow_over` | **Snow over windows.** It also snows in front of them; this keeps the screen busy. Only counts while `snow` is `on`. | `on` or `off` | `off` |

## Desktop


### Icons

| Key | What it does | Values | Usual |
|---|---|---|---|
| `icons` | **Show icons.** Your files, folders and apps on the wallpaper. | `on` or `off` | `on` |
| `icons_look` | **Look.** Drawn with letters, simple symbols, or the usual pictures. Pictures need ImageMagick and an icon theme. Only counts while `icons` is `on`. | `letters`, `symbols`, `pictures` | `letters` |
| `icons_size` | **Size.** How big each icon is. Only counts while `icons` is `on`. | 24 to 256 pixels | `64` |
| `icons_colors` | **Colors.** One or more, from the top of an icon to its bottom. Only counts while `icons` is `on` and `icons_look` is not `pictures`. | text | *the colors of the theme* |
| `icons_plate` | **Behind each icon.** A panel or a frame of its own for every icon. Only counts while `icons` is `on`. | `none`, `panel`, `frame` | `none` |
| `icons_mark` | **Picked icons get.** Also the one under the pointer, only quieter. Only counts while `icons` is `on`. | `panel`, `frame`, `corners`, `invert` | `panel` |
| `icons_arrive` | **Icons appear.** When the last window in front of them is gone. Only counts while `icons` is `on` and `animations` is `on`. | `fade`, `wave`, `drop`, `off` | `fade` |
| `icons_open` | **Open with.** How many clicks it takes to open something. Double or single. Only counts while `icons` is `on`. | `double`, `single` | `double` |
| `icons_drawings` 🔨 | **Own drawings.** A text file with your own icons made of letters. A path; the wiki shows how such a file looks. Only counts while `icons` is `on` and `icons_look` is `letters`. | text | *the ones of RuneWM* |

### Places of the icons

| Key | What it does | Values | Usual |
|---|---|---|---|
| `icons_order` | **Order.** Own keeps them where you drag them. Only counts while `icons` is `on`. | `own`, `name`, `kind`, `date`, `size` | `own` |
| `icons_folders_first` | **Folders first.** Folders stand before everything else. Only counts while `icons` is `on` and `icons_order` is not `kind`. | `on` or `off` | `on` |
| `icons_reverse` | **The other way round.** Z before A, old before new, small before big. Only counts while `icons` is `on` and `icons_order` is not `own`. | `on` or `off` | `off` |
| `icons_side` | **Begin at.** The side of the screen where the icons start. Only counts while `icons` is `on`. | `right`, `left` | `left` |
| `icons_bottom` | **Begin at the bottom.** They grow upwards from the lower corner. Only counts while `icons` is `on`. | `on` or `off` | `off` |
| `icons_rows` 🔨 | **Fill rows first.** Side by side first, and only then below each other. Only counts while `icons` is `on`. | `on` or `off` | `off` |
| `icons_gap` | **Space between them.** 0 is as close as their names allow. Only counts while `icons` is `on`. | 0 to 120 pixels | `0` |
| `icons_margin` 🔨 | **Space to the edge.** How far they stay away from the edge of the screen. Only counts while `icons` is `on`. | 0 to 400 pixels | `10` |

### Names of the icons

| Key | What it does | Values | Usual |
|---|---|---|---|
| `icons_names` | **Names.** Write the name of each icon. Only counts while `icons` is `on`. | `on` or `off` | `on` |
| `icons_name_at` | **Where.** Beside looks like a list. Only counts while `icons` is `on` and `icons_names` is `on`. | `below`, `beside` | `below` |
| `icons_name_width` 🔨 | **Letters in a line.** Longer names go on in the next line. Only counts while `icons` is `on` and `icons_names` is `on`. | 4 to 40 | `12` |
| `icons_name_lines` 🔨 | **Lines.** What doesn't fit ends with three dots. Only counts while `icons` is `on` and `icons_names` is `on`. | 1 to 5 | `2` |
| `icons_name_shade` 🔨 | **Shade behind names.** Keeps them readable on any wallpaper. Only counts while `icons` is `on` and `icons_names` is `on`. | `on` or `off` | `on` |
| `icons_name_color` | **Color of the names.** One or more, from the first letter to the last. Only counts while `icons` is `on` and `icons_names` is `on`. | text | *the color of the text* |
| `icons_endings` | **Endings.** Show the .png in picture.png. Only counts while `icons` is `on` and `icons_names` is `on`. | `on` or `off` | `on` |

### What is on the desktop

| Key | What it does | Values | Usual |
|---|---|---|---|
| `icons_home` | **Home folder.** Show an icon for your home folder. Only counts while `icons` is `on`. | `on` or `off` | `on` |
| `icons_trash` | **Trash.** Drop files on it to throw them away. Only counts while `icons` is `on`. | `on` or `off` | `on` |
| `icons_hidden` | **Hidden files.** Show files whose names begin with a dot, too. Only counts while `icons` is `on`. | `on` or `off` | `off` |
| `icons_folder` | **Folder.** The folder that is shown on the desktop. Nothing for the Desktop folder of your system, or a path such as ~/Things. Only counts while `icons` is `on`. | text | *your Desktop folder* |

### Widgets

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget_clock` | **Clock.** The time in big letters. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_calendar` | **Calendar.** This month, with today marked. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_system` | **System.** Processor, memory, disk, temperature and network. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_music` | **Music.** What is playing, with buttons. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_notes` | **Notes.** A text of yours, click it to write. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_picture` | **Letterscape.** A small picture made of letters. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_rune` | **Rune of the day.** An old letter, its name and what it stands for. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_pc` | **This PC.** The logo, and what is in your computer. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_graph` | **Graph.** Processor, memory or network over the last minutes. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_countdown` | **Countdown.** The days until something you are waiting for. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_todo` | **To do.** A list to tick off. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_timer` | **Timer.** Some time to work, then a break. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_weather` | **Weather.** Now and the next days, from open-meteo.com. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |
| `widget_keys` | **Shortcuts.** The ones you want to learn. Off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. | anything you type | `off` |

### Look of the widgets

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget_frame` | **Frame.** The same frame as windows, a plain panel, or only the text. | `frame`, `panel`, `none` | `frame` |
| `widget_opacity` | **Opacity.** Lower lets the wallpaper shine through. | 20 to 100 percent | `100` |
| `widget_size` | **Size of all.** 1 is as big as normal text. | 0.5 to 4 times | `1` |
| `widget_colors` | **Colors.** Two or more, instead of the accents of your theme. | text | *the colors of the theme* |
| `widget_color` 🔨 | **Colors of a single widget.** Its name, then its accent, its text, and what is behind. Such as `widget_color = clock #ff9ec4 #ffffff #201018`. | can be there many times | *nothing* |
| `widget_titles` | **Titles.** The name of a widget in its frame. Only counts while `widget_frame` is `frame`. | `on` or `off` | `on` |
| `widget_gap` 🔨 | **Space between them.** For those that share a corner. | 0 to 200 pixels | `20` |
| `widget_margin` 🔨 | **Space to the edge.** How far they stay away from the edge of the screen. | 0 to 400 pixels | `24` |
| `widget_fixed` | **Lock their places.** Widgets can't be dragged by accident. | `on` or `off` | `off` |

### Size of a single widget

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget_clock_zoom` | **Clock.** On top of the size of all widgets. Only counts while `widget_clock` is not `off`. | 0.5 to 4 times | `1` |
| `widget_calendar_zoom` | **Calendar.** On top of the size of all widgets. Only counts while `widget_calendar` is not `off`. | 0.5 to 4 times | `1` |
| `widget_system_zoom` | **System.** On top of the size of all widgets. Only counts while `widget_system` is not `off`. | 0.5 to 4 times | `1` |
| `widget_music_zoom` | **Music.** On top of the size of all widgets. Only counts while `widget_music` is not `off`. | 0.5 to 4 times | `1` |
| `widget_notes_zoom` | **Notes.** On top of the size of all widgets. Only counts while `widget_notes` is not `off`. | 0.5 to 4 times | `1` |
| `widget_picture_zoom` | **Letterscape.** On top of the size of all widgets. Only counts while `widget_picture` is not `off`. | 0.5 to 4 times | `1` |
| `widget_rune_zoom` | **Rune of the day.** On top of the size of all widgets. Only counts while `widget_rune` is not `off`. | 0.5 to 4 times | `1` |
| `widget_pc_zoom` | **This PC.** On top of the size of all widgets. Only counts while `widget_pc` is not `off`. | 0.5 to 4 times | `1` |
| `widget_graph_zoom` | **Graph.** On top of the size of all widgets. Only counts while `widget_graph` is not `off`. | 0.5 to 4 times | `1` |
| `widget_countdown_zoom` | **Countdown.** On top of the size of all widgets. Only counts while `widget_countdown` is not `off`. | 0.5 to 4 times | `1` |
| `widget_todo_zoom` | **To do.** On top of the size of all widgets. Only counts while `widget_todo` is not `off`. | 0.5 to 4 times | `1` |
| `widget_timer_zoom` | **Timer.** On top of the size of all widgets. Only counts while `widget_timer` is not `off`. | 0.5 to 4 times | `1` |
| `widget_weather_zoom` | **Weather.** On top of the size of all widgets. Only counts while `widget_weather` is not `off`. | 0.5 to 4 times | `1` |
| `widget_keys_zoom` | **Shortcuts.** On top of the size of all widgets. Only counts while `widget_keys` is not `off`. | 0.5 to 4 times | `1` |

### Rune, PC, graph and countdown

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget_rune_letter` | **Rune.** Always this one. Ideas: `ᚠ`, `ᚢ`, `ᚦ`, `ᚨ`, `ᚱ`, `ᚲ`. Only counts while `widget_rune` is not `off`. | anything you type | *another one every day* |
| `widget_rune_size` 🔨 | **Height of the rune.** How many lines of letters it is made of. Only counts while `widget_rune` is not `off`. | 5 to 40 lines | `10` |
| `widget_pc_logo` | **Logo.** The rune stone beside what is in your computer. Only counts while `widget_pc` is not `off`. | `on` or `off` | `on` |
| `widget_graph_of` | **Graph of.** What it shows. Only counts while `widget_graph` is not `off`. | `cpu`, `memory`, `download`, `upload` | `cpu` |
| `widget_graph_width` 🔨 | **Width of the graph.** In letters; each is two seconds. Only counts while `widget_graph` is not `off`. | 10 to 120 | `40` |
| `widget_graph_height` 🔨 | **Height of the graph.** More lines show smaller changes. Only counts while `widget_graph` is not `off`. | 1 to 30 lines | `6` |
| `widget_countdown_to` | **Count down to.** Month and day, or year, month and day. A day such as 2027-01-01, or 12-24 for every year; with a time such as 18:00 after it if you want. Ideas: `01-01`, `12-24`, `2027-01-01 00:00`. Only counts while `widget_countdown` is not `off`. | anything you type | `01-01` |
| `widget_countdown_text` | **What happens then.** Shown below the number of days. Only counts while `widget_countdown` is not `off`. | text | `the new year` |

### Clock widget

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget_clock_style` | **Digits.** What the big digits are made of. Only counts while `widget_clock` is not `off`. | `blocks`, `runes`, `digits`, `lines`, `hands`, `binary`, `plain` | `blocks` |
| `widget_clock_size` | **Size.** How big the digits are. Only counts while `widget_clock` is not `off` and `widget_clock_style` is not `plain` or `lines` or `binary`. | 1 to 4 times | `1` |
| `widget_clock_letter` 🔨 | **Letter.** Blocks are drawn with this letter. Ideas: `█`, `▓`, `▒`, `#`, `@`, `0`. Only counts while `widget_clock` is not `off` and `widget_clock_style` is `blocks`. | anything you type | `█` |
| `widget_clock_text` 🔨 | **Time.** How the time is written. The codes of strftime, as in clock. Ideas: `%H:%M`, `%I:%M %p`, `%H:%M:%S`, `%H.%M`. Only counts while `widget_clock` is not `off`. | anything you type | `%H:%M` |
| `widget_clock_date` | **Date.** The line below the time. Ideas: `%A, %d %B`, `%a %d %b`, `%d/%m/%Y`, `%Y-%m-%d`. Only counts while `widget_clock` is not `off`. | anything you type | `%A, %d %B` |

### Notes and Letterscape

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget_notes_file` 🔨 | **Notes file.** The text file that the notes show. A path; one without a / at the start is beside the config file. Only counts while `widget_notes` is not `off`. | text | `notes.txt` |
| `widget_picture_file` | **Picture.** The picture that is turned into letters. A picture file (needs ImageMagick), or your own art in a .txt file. Only counts while `widget_picture` is not `off`. | one of the drawings (see [Wallpaper and Snow](Wallpaper-and-Snow.md)), or a file | *nothing* |
| `widget_picture_size` | **Height.** How many lines of letters it has. Only counts while `widget_picture` is not `off`. | 4 to 50 lines | `12` |

### To do, timer, weather, shortcuts

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget_todo_lines` | **Longest list.** The rest is counted below. Only counts while `widget_todo` is not `off`. | 3 to 40 lines | `12` |
| `widget_todo_done` | **Show what is done.** Until you press [clear done]. Only counts while `widget_todo` is not `off`. | `on` or `off` | `on` |
| `widget_todo_file` 🔨 | **File of the list.** A text file, or Markdown with - [ ] in front. A path; one without a / at the start is beside the config file. Only counts while `widget_todo` is not `off`. | text | `todo.txt` |
| `widget_timer_minutes` | **Time to work.** A shortcut can start it, too. Only counts while `widget_timer` is not `off`. | 1 to 180 minutes | `25` |
| `widget_timer_break` | **Break.** Begins by itself when the time is up. Only counts while `widget_timer` is not `off`. | 0 to 60 minutes; 0 means none | `5` |
| `widget_weather_place` | **Place.** A city. Only this name is sent to open-meteo.com. A city, or two numbers such as 21.03,105.85. Only counts while `widget_weather` is not `off`. | text | *none yet* |
| `widget_weather_units` | **Degrees.** Fahrenheit comes with miles. Only counts while `widget_weather` is not `off`. | `celsius`, `fahrenheit` | `celsius` |
| `widget_weather_days` | **Days to come.** A line for each of them. Only counts while `widget_weather` is not `off`. | 0 to 6; 0 means none | `3` |
| `widget_keys_show` 🔨 | **Shortcuts on it.** What they do, with commas. The same words as in bind, such as apps, close, workspace 1. Only counts while `widget_keys` is not `off`. | text | `apps, terminal, browser, files, windows, close, float, maximize, overview, control, screenshot, settings, lock, power` |

### Widgets of your own

| Key | What it does | Values | Usual |
|---|---|---|---|
| `widget` 🔨 | **Widget.** A name, a place, seconds, and a command to show. Name place seconds command. The place is a corner such as topright, or percent such as 20,75. Colors of the command are shown. A program that never ends can start a new page with a form feed. | can be there many times | *nothing* |
| `widget_click` 🔨 | **Click on a widget.** The name of a widget, and what a click on it runs. | can be there many times | *nothing* |

### Screen corners

| Key | What it does | Values | Usual |
|---|---|---|---|
| `corner_topleft` | **Top left.** What happens when you push the mouse into this corner. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |
| `corner_topright` | **Top right.** What happens when you push the mouse into this corner. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |
| `corner_bottomleft` | **Bottom left.** What happens when you push the mouse into this corner. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |
| `corner_bottomright` | **Bottom right.** What happens when you push the mouse into this corner. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |

## Windows


### Window mode

| Key | What it does | Values | Usual |
|---|---|---|---|
| `window_mode` | **Window mode.** Tiles share the screen, free windows lie on top of each other. | `tiles`, `free` | `tiles` |

### Tiles

| Key | What it does | Values | Usual |
|---|---|---|---|
| `tiling` | **Layout.** How windows share the screen. Only counts while `window_mode` is `tiles`. | `halves`, `main`, `columns`, `rows`, `grid`, `tabs` | `halves` |
| `main_side` | **Big window.** The others share the rest of the screen. Only counts while `window_mode` is `tiles` and `tiling` is `main`. | `left`, `right`, `top`, `bottom`, `middle` | `left` |
| `main_size` | **Size of the big window.** Dragging its edge changes it, too. Only counts while `window_mode` is `tiles` and `tiling` is `main`. | 10 to 90 percent | `55` |
| `main_count` 🔨 | **How many big windows.** They share the big part of the screen. Only counts while `window_mode` is `tiles` and `tiling` is `main`. | 1 to 5 | `1` |
| `new_tiles` | **New tiles open.** Which way the room is shared with the last window. Only counts while `window_mode` is `tiles` and `tiling` is `halves`. | `auto`, `right`, `below` | `auto` |
| `new_place` | **New tiles go.** Their place in the row of windows. Only counts while `window_mode` is `tiles` and `tiling` is not `halves`. | `after`, `first`, `last` | `after` |
| `tab_width` 🔨 | **Width of a tab.** In letters; tabs get narrower when there are many. Only counts while `window_mode` is `tiles` and `tiling` is `tabs`. | 0 to 80; 0 means widest | `26` |
| `alone` | **A window on its own.** Only one tile, or a maximized window. | `same`, `close`, `bare` | `same` |
| `workspace_tiling` 🔨 | **Workspaces with their own layout.** The number of a workspace and a layout. Such as `workspace_tiling = 3 columns`. | can be there many times | *nothing* |

### Frame

| Key | What it does | Values | Usual |
|---|---|---|---|
| `frame` 🪟 | **Frame style.** The line around every window. Own is drawn with the letters in frame_text. | `round`, `square`, `double`, `retro`, `own` | `round` |
| `frame_text` 🪟 | **Runeframe.** Eight letters, clockwise from the top left corner. Ideas: `╔═╗║╝═╚║`, `╭─╮│╯─╰│`, `┏━┓┃┛━┗┃`, `+-+\|+-+\|`, `/~\\|/~\\|`, `████████`. Only counts while `frame` is `own` or `retro`. | anything you type | `╔═╗║╝═╚║` |
| `border` 🪟 | **Frame width.** How thick the line is. Only counts while `frame` is not `own` or `retro`. | 1 to 4 pixels | `2` |
| `radius` 🪟 | **Round corners.** How round the corners of windows are. Only counts while `frame` is `round`. | 0 to 60 pixels; 0 means square | `10` |
| `frame_colors` 🪟 | **Frame colors.** One to four colors and an angle, for the active window. Such as #ff9ec4 #9fd8ff 45deg. Ideas: `#ff9ec4 #9fd8ff 45deg`, `#f5c2e7 #cba6f7 #89b4fa 90deg`, `#ffd166 #ef476f 0deg`. | anything you type | *from the theme* |
| `frame_colors_inactive` 🔨 🪟 | **Frame colors of other windows.** The same for windows that are not active. Two more letters make a color see-through, such as #44444480. Ideas: `#444444`, `#44444480`. | anything you type | *from the theme* |
| `frame_spin` 🪟 | **Runelight.** Seconds the frame colors take to travel once around. | 0 to 120 seconds; 0 means still | `0` |

### Space

| Key | What it does | Values | Usual |
|---|---|---|---|
| `gaps` 🪟 | **Gap between windows.** 0 puts them side by side. | 0 to 40 pixels | `8` |
| `gaps_out` | **Gap to the screen edge.** On top of the gap between windows. | 0 to 200 pixels | `0` |

### Title and buttons

| Key | What it does | Values | Usual |
|---|---|---|---|
| `title` 🪟 | **Title.** Where the name of the window stands. | `left`, `center`, `off` | `left` |
| `title_text` 🔨 🪟 | **Title text.** {title}, {app} and {ws} (its workspace) are filled in. Ideas: `{title}`, `{app}`, `« {title} »`, `{app} ᛫ {title}`, `{ws}:{title}`. Only counts while `title` is not `off`. | anything you type | `{title}` |
| `title_most` 🔨 | **Longest title.** In letters, the rest is cut off. Only counts while `title` is not `off`. | 0 to 200; 0 means no limit | `0` |
| `title_bold` 🔨 | **Bold title.** Which windows have their name in thick letters. Only counts while `title` is not `off`. | `active`, `always`, `never` | `active` |
| `title_colors` | **Colors of the title.** What is behind the name, and then the name itself. #ff9ec4 #1b1016. Only counts while `title` is not `off`. | text | *as in the theme* |
| `title_colors_inactive` 🔨 | **Colors without the focus.** The same for all other windows. Only counts while `title` is not `off`. | text | *as in the theme* |
| `buttons` 🪟 | **Buttons.** For minimize, maximize and close. Text shows what is in button_text. | `icons`, `dots`, `text`, `off` | `icons` |
| `button_text` 🪟 | **Letters on the buttons.** Minimize, maximize and close, with spaces between. Ideas: `_ + x`, `− □ ×`, `ᛚ ᛟ ᚷ`, `▁ ▢ ✕`, `[_] [+] [x]`. Only counts while `buttons` is `text`. | anything you type | `_ + x` |
| `buttons_side` 🪟 | **Side of the buttons.** Left is where Macs have them, right is where Windows has them. Only counts while `buttons` is not `off`. | `right`, `left` | `right` |
| `buttons_shown` | **Which buttons, from left to right.** All three work with the keyboard too. Ideas: `close`, `maximize close`, `minimize close`, `minimize maximize close`, `close minimize maximize`. Only counts while `buttons` is not `off`. | anything you type | *all three* |
| `buttons_when` | **Buttons are seen.** They stay where they are and can always be clicked. Only counts while `buttons` is not `off`. | `always`, `active`, `pointer` | `always` |
| `buttons_width` 🔨 | **Room for a button.** A wide one is easier to hit. Only counts while `buttons` is not `off`. | 16 to 80 pixels | `26` |
| `buttons_colors` 🔨 | **Colors of the buttons.** For minimize, maximize and close. #febc2e #28c840 #ff5f57. Only counts while `buttons` is not `off`. | text | *the usual ones* |

### Clicks on the title

| Key | What it does | Values | Usual |
|---|---|---|---|
| `title_double` | **Two quick clicks.** The first of them already takes hold of the window. Only counts while `title` is not `off`. | `nothing`, `maximize`, `fullscreen`, `minimize`, `float`, `top`, `close`, `menu` | `maximize` |
| `title_middle` | **Middle button.** The wheel is also a button. Only counts while `title` is not `off`. | `nothing`, `maximize`, `fullscreen`, `minimize`, `float`, `top`, `close`, `menu` | `close` |
| `title_right` | **Right button.** The menu has everything that can be done with a window. Only counts while `title` is not `off`. | `nothing`, `maximize`, `fullscreen`, `minimize`, `float`, `top`, `close`, `menu` | `menu` |
| `title_wheel` | **Wheel.** Turned while the mouse is on a title. Only counts while `title` is not `off`. | `nothing`, `opacity`, `workspace` | `nothing` |

### Floating windows

| Key | What it does | Values | Usual |
|---|---|---|---|
| `float_place` | **They open.** Dialogs always open over their window. | `middle`, `mouse`, `room` | `middle` |
| `float_size` | **Size of a new window.** Of the screen; the usual is what the app wants. | 0 to 100 percent; 0 means usual | `0` |
| `drag_opacity` 🔨 | **Opacity while you move it.** Less than 100% shows what is behind it. | 20 to 100 percent | `100` |
| `float_remember` | **Remember their place.** An app opens where and as big as you closed it. | `on` or `off` | `off` |

### Pockets

| Key | What it does | Values | Usual |
|---|---|---|---|
| `pocket_at` | **Place.** A pocket hides a window until you press its shortcut. | `middle`, `top`, `bottom`, `left`, `right` | `middle` |
| `pocket_wide` | **Width.** Of the screen. | 20 to 100 percent | `70` |
| `pocket_high` | **Height.** Of the screen without the bar. | 20 to 100 percent | `70` |
| `pocket_away` | **Put away with a click beside it.** The shortcut always does that. | `on` or `off` | `off` |

### Overview

| Key | What it does | Values | Usual |
|---|---|---|---|
| `overview_shows` | **Small workspaces show.** Super+O shows all workspaces at once. | `windows`, `names` | `windows` |
| `overview_empty` | **Empty workspaces.** To put a window there, or to go there. | `on` or `off` | `on` |
| `overview_paper` | **Wallpaper.** In every small workspace and behind them. | `on` or `off` | `on` |
| `overview_dim` 🔨 | **Darken the wallpaper behind.** So that the small workspaces stand out. Only counts while `overview_paper` is `on`. | 0 to 100 percent | `60` |
| `overview_gap` 🔨 | **Space between them.** Less space makes them bigger. | 0 to 120 pixels | `24` |
| `overview_columns` 🔨 | **Beside each other.** How many workspaces are in a row. | 0 to 10  ; 0 means automatic | `0` |
| `overview_time` 🔨 | **Time to open.** The way from one workspace to all of them. Only counts while `animations` is `on`. | 0 to 3000 milliseconds | `320` |

### Shadow

| Key | What it does | Values | Usual |
|---|---|---|---|
| `shadow` 🪟 | **Shadow size.** How far the shadow under a window reaches. | 0 to 100 pixels; 0 means none | `20` |
| `shadow_strength` 🪟 | **Shadow strength.** 100% is as dark as it gets. Only counts while `shadow` is not `0`. | 0 to 100 percent | `35` |
| `shadow_of` 🔨 | **Shadows for.** Which windows have one. Only counts while `shadow` is not `0`. | `all`, `active`, `floating` | `all` |
| `shadow_down` 🔨 | **Shadow falls down.** In parts of its size; less than 0 is up. Only counts while `shadow` is not `0`. | -100 to 100 percent; 0 means not at all | `20` |
| `shadow_right` 🔨 | **Shadow falls to the right.** In parts of its size; less than 0 is to the left. Only counts while `shadow` is not `0`. | -100 to 100 percent; 0 means not at all | `0` |
| `shadow_color` 🪟 | **Shadow color.** Something bright makes windows glow. Only counts while `shadow` is not `0`. | a color such as `#9fd8ff` | `#000000` |

### See-through windows

| Key | What it does | Values | Usual |
|---|---|---|---|
| `opacity` | **Opacity of the active window.** Less than 100% lets the wallpaper shine through. | 20 to 100 percent | `100` |
| `opacity_inactive` | **Opacity of other windows.** The same for windows that are not active. | 20 to 100 percent | `100` |
| `darken` 🪟 | **Darken other windows.** Makes it easier to see which window is active. | 0 to 80 percent; 0 means not at all | `0` |
| `behind` 🔨 🪟 | **Behind see-through windows.** Clear shows what is there, color is only the background color. | `clear`, `color` | `clear` |

### Behavior

| Key | What it does | Values | Usual |
|---|---|---|---|
| `follow_mouse` | **Mouse picks the window.** The window under the mouse is active, without a click. | `on` or `off` | `on` |
| `mouse_along` | **Mouse goes along.** It jumps to the window you pick with the keyboard. | `on` or `off` | `off` |
| `new_focus` | **New windows are active.** Off lets you go on typing where you are. | `on` or `off` | `on` |
| `focus_edge` 🔨 | **After the last window.** Where the keys for the next window go from there. | `stop`, `around`, `workspace` | `stop` |

## Snapping


### Snapping

| Key | What it does | Values | Usual |
|---|---|---|---|
| `snap` | **Snap windows.** Windows take part of the screen when dragged to its edge. | `on` or `off` | `on` |
| `snap_distance` | **Pull of edges.** From how far away a dragged window sticks to an edge. Only counts while `snap` is `on`. | 0 to 200 pixels; 0 means none | `16` |

### Where a window lands

| Key | What it does | Values | Usual |
|---|---|---|---|
| `snap_left` 🔨 | **At the left edge.** When you drag a window there and let go. Left, top, width and height in percent; or maximize, or off. Only counts while `snap` is `on`. | anything you type | `0 0 50 100` |
| `snap_right` 🔨 | **At the right edge.** The numbers are left, top, width and height in percent. Only counts while `snap` is `on`. | anything you type | `50 0 50 100` |
| `snap_top` 🔨 | **At the top edge.** The whole screen, or only a half. Only counts while `snap` is `on`. | anything you type | `maximize` |
| `snap_bottom` 🔨 | **At the bottom edge.** Off is safest if your windows often touch it. Only counts while `snap` is `on`. | anything you type | `0 50 100 50` |
| `snap_topleft` 🔨 | **In the top left corner.** Corners win over edges. Only counts while `snap` is `on`. | anything you type | `0 0 50 50` |
| `snap_topright` 🔨 | **In the top right corner.** Such as a quarter of the screen. Only counts while `snap` is `on`. | anything you type | `50 0 50 50` |
| `snap_bottomleft` 🔨 | **In the bottom left corner.** Such as a quarter of the screen. Only counts while `snap` is `on`. | anything you type | `0 50 50 50` |
| `snap_bottomright` 🔨 | **In the bottom right corner.** Such as a quarter of the screen. Only counts while `snap` is `on`. | anything you type | `50 50 50 50` |

## Animations


### Animations

| Key | What it does | Values | Usual |
|---|---|---|---|
| `animations` | **Animations.** Turn this off and everything happens at once. | `on` or `off` | `on` |
| `calm` | **Calm.** Nothing moves, things only fade in and out. Only counts while `animations` is `on`. | `on` or `off` | `off` |
| `speed` | **Animation speed.** 2 is twice as fast, 0.5 takes twice as long. Only counts while `animations` is `on`. | 0.1 to 10 times | `1` |

### Windows

| Key | What it does | Values | Usual |
|---|---|---|---|
| `open` 🪟 | **Windows appear.** Runecast writes the window, letter by letter. Only counts while `animations` is `on` and `calm` is `off`. | `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `runes` |
| `open_from` 🪟 | **From.** Auto is the side of the screen where the window is. Only counts while `animations` is `on` and `calm` is `off`. | `auto`, `center`, `edges`, `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright`, `doors`, `curtain`, `pointer`, `random` | `auto` |
| `close` 🪟 | **Windows disappear.** Runecast lets it crumble into letters. Only counts while `animations` is `on` and `calm` is `off`. | `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `runes` |
| `close_to` 🪟 | **To.** The last bit of a window is seen there. Only counts while `animations` is `on` and `calm` is `off`. | `auto`, `center`, `edges`, `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright`, `doors`, `curtain`, `pointer`, `random` | `auto` |

### Menus and notifications

| Key | What it does | Values | Usual |
|---|---|---|---|
| `menu_open` | **Menus appear.** Also this window, the app list and the power menu. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `menu_close` | **Menus disappear.** How a menu goes away. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `menu_from` | **Menus come from.** Auto is the side where the button is that opens it. Only counts while `animations` is `on` and `calm` is `off`. | `auto`, `center`, `edges`, `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright`, `doors`, `curtain`, `pointer`, `random` | `auto` |
| `menu_lines` | **Lines leave a list.** Such as notifications that you clear. Only counts while `animations` is `on` and `calm` is `off`. | `crumble`, `wipe`, `slide`, `off` | `crumble` |
| `notes_open` | **Notifications appear.** How a new notification comes in. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `notes_close` | **Notifications disappear.** How it goes away. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `notes_from` | **Notifications come from.** Auto is the side of the screen they are at. Only counts while `animations` is `on` and `calm` is `off`. | `auto`, `center`, `edges`, `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright`, `doors`, `curtain`, `pointer`, `random` | `auto` |

### Start and end

| Key | What it does | Values | Usual |
|---|---|---|---|
| `welcome` | **The desktop comes.** After you have logged in. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `farewell` | **The desktop goes.** When you log out. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `welcome_from` | **Where both begin.** Which part of the screen is first. Only counts while `animations` is `on` and `calm` is `off`. | `auto`, `center`, `edges`, `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright`, `doors`, `curtain`, `pointer`, `random` | `auto` |
| `welcome_time` 🔨 | **Time for each.** 1000 ms are one second. Only counts while `animations` is `on`. | 0 to 3000 milliseconds | `700` |

### Workspaces

| Key | What it does | Values | Usual |
|---|---|---|---|
| `switch` | **Workspaces change.** How you get from one workspace to the next. Only counts while `animations` is `on` and `calm` is `off`. | `slide`, `runes`, `unroll`, `glitch`, `fade`, `off` | `slide` |
| `switch_way` | **Workspaces lie.** Auto goes the same way as the bar. Only counts while `animations` is `on` and `calm` is `off` and `switch` is not `fade` or `off`. | `auto`, `across`, `down` | `auto` |

### Runecast

| Key | What it does | Values | Usual |
|---|---|---|---|
| `runes_pattern` 🪟 | **Pattern.** How the letters spread over the window. Only counts while `animations` is `on` and `calm` is `off`. | `wave`, `streaks`, `blinds`, `spiral`, `chess`, `scatter` | `wave` |
| `runes_colors` 🪟 | **Colors.** One or two colors for the letters at the front. Such as `#ff5f9e #ffd75f`. Only counts while `animations` is `on` and `calm` is `off`. | text | *the accent color* |
| `runes_size` 🪟 | **Size of the letters.** 1 is as big as the text of RuneWM. Only counts while `animations` is `on` and `calm` is `off`. | 0.5 to 6 times | `1` |
| `runes_trail` 🔨 🪟 | **How long letters stay.** Until the window itself is there. Only counts while `animations` is `on` and `calm` is `off`. | 5 to 90 percent | `34` |
| `runes_ragged` 🔨 🪟 | **Torn edge.** 0% is a clean edge, a lot looks like dust. Only counts while `animations` is `on` and `calm` is `off`. | 0 to 90 percent | `16` |
| `runes_shuffle` 🔨 🪟 | **Letters change.** How often in a second each one turns into another. Only counts while `animations` is `on` and `calm` is `off`. | 0 to 60 times; 0 means never | `22` |

### Timing

| Key | What it does | Values | Usual |
|---|---|---|---|
| `curve` | **Curve.** How movements start and stop. Soft, or the four numbers of a cubic-bezier; below 0 and above 1 it swings. Ideas: `soft`, `0 0 1 1`, `0.3 0 0.2 1`, `0.34 1.56 0.64 1`, `0.68 -0.4 0.3 1.4`. Only counts while `animations` is `on`. | anything you type | `soft` |
| `open_time` 🔨 🪟 | **Time to appear.** 1000 ms are one second. Only counts while `animations` is `on`. | 0 to 3000 milliseconds | `420` |
| `close_time` 🔨 🪟 | **Time to disappear.** 0 lets windows vanish at once. Only counts while `animations` is `on`. | 0 to 3000 milliseconds | `420` |
| `move_time` 🔨 | **Time to move.** When windows change their place or size. Only counts while `animations` is `on`. | 0 to 3000 milliseconds | `260` |
| `menu_time` 🔨 | **Time of a menu.** Menus and notifications; they go a bit faster than they come. Only counts while `animations` is `on`. | 0 to 3000 milliseconds | `260` |
| `switch_time` 🔨 | **Time to change the workspace.** How long the way to another workspace takes. Only counts while `animations` is `on`. | 0 to 3000 milliseconds | `420` |
| `open_curve` 🔨 🪟 | **Curve of appearing.** Only for windows that appear. Ideas: `soft`, `0 0 1 1`, `0.3 0 0.2 1`, `0.34 1.56 0.64 1`, `0.68 -0.4 0.3 1.4`. Only counts while `animations` is `on`. | anything you type | *same as Curve* |
| `close_curve` 🔨 🪟 | **Curve of disappearing.** Only for windows that disappear. Ideas: `soft`, `0 0 1 1`, `0.3 0 0.2 1`, `0.34 1.56 0.64 1`, `0.68 -0.4 0.3 1.4`. Only counts while `animations` is `on`. | anything you type | *same as Curve* |
| `move_curve` 🔨 | **Curve of moving.** Only for windows that change their place or size. Ideas: `soft`, `0 0 1 1`, `0.3 0 0.2 1`, `0.34 1.56 0.64 1`, `0.68 -0.4 0.3 1.4`. Only counts while `animations` is `on`. | anything you type | *same as Curve* |
| `switch_curve` 🔨 | **Curve of changing the workspace.** Only for the way to another workspace. Ideas: `soft`, `0 0 1 1`, `0.3 0 0.2 1`, `0.34 1.56 0.64 1`, `0.68 -0.4 0.3 1.4`. Only counts while `animations` is `on`. | anything you type | *same as Curve* |

### Pop and slide

| Key | What it does | Values | Usual |
|---|---|---|---|
| `pop_size` 🔨 🪟 | **Pop starts at.** Of its size; above 100% it comes down from above. Only counts while `animations` is `on` and `calm` is `off`. | 0 to 200 percent | `86` |
| `slide_by` 🔨 🪟 | **Slide goes.** How far away it starts. Only counts while `animations` is `on` and `calm` is `off`. | 0 to 2000 pixels | `90` |

### Shaders

| Key | What it does | Values | Usual |
|---|---|---|---|
| `effect_shader` 🔨 | **Own window effect.** A shader file, for windows that appear or disappear with own. A file with a shader, for open = own and close = own. | a file, see [Shaders](Shaders.md) | *nothing* |
| `screen_shader` 🔨 | **Screen shader.** A shader file that the whole screen goes through. | a file, see [Shaders](Shaders.md) | *nothing* |

## Bar


### Bar

| Key | What it does | Values | Usual |
|---|---|---|---|
| `bar` | **Place.** Where the bar is on the screen. | `top`, `bottom`, `left`, `right`, `off` | `top` |
| `bar_style` | **Style.** Pills float, an island is one pill for everything. Only counts while `bar` is not `off`. | `pills`, `island`, `boxes`, `solid`, `slim` | `pills` |
| `bar_height` | **Height.** At the top or the bottom. Not for the slim one. Only counts while `bar` is `top` or `bottom`. | 24 to 80 pixels | `40` |
| `bar_width` | **Width.** On the left or the right side. Only counts while `bar` is `left` or `right`. | 44 to 160 pixels | `64` |
| `bar_margin` | **Distance from the edge.** Lifts the bar off the edges of the screen. Only counts while `bar` is not `off`. | 0 to 100 pixels | `0` |
| `bar_hide` | **Hide it.** It comes when the pointer is at that edge of the screen. Only counts while `bar` is not `off`. | `on` or `off` | `off` |
| `bar_opacity` | **Opacity.** 0% leaves only the text. Only counts while `bar` is not `off`. | 0 to 100 percent | `100` |
| `bar_hide_after` 🔨 | **It goes away after.** Once the pointer has left it. Only counts while `bar` is not `off` and `bar_hide` is `on`. | 0 to 5000 milliseconds; 0 means at once | `0` |
| `bar_length` | **Length.** Of the side of the screen it is on. Only counts while `bar` is not `off`. | 20 to 100 percent | `100` |
| `bar_align` | **Position.** Start is the left, or the top on a side. Only counts while `bar` is not `off` and `bar_length` is not `100` or `bar` is not `off` and `bar_style` is `island`. | `start`, `middle`, `end` | `middle` |

### Look of the bar

| Key | What it does | Values | Usual |
|---|---|---|---|
| `bar_shows` | **Icons or text.** Only icons take less room, the rest is in their tips. Only counts while `bar` is not `off`. | `both`, `icons`, `text` | `both` |
| `bar_tips` | **Tips.** Says what a part is when the pointer rests on it. Only counts while `bar` is not `off`. | `on` or `off` | `on` |
| `bar_tips_after` 🔨 | **Tips come after.** How long the pointer has to rest first. Only counts while `bar` is not `off` and `bar_tips` is `on`. | 0 to 3000 milliseconds; 0 means at once | `500` |
| `bar_icon_size` | **Size of icons.** 18 fits the usual bar. Only counts while `bar` is not `off`. | 10 to 40 pixels | `18` |
| `bar_gap` | **Space between parts.** 0 puts them side by side. Only counts while `bar` is not `off` and `bar_style` is `pills` or `boxes` or `solid`. | 0 to 40 pixels | `6` |
| `bar_join` | **Small parts share a box.** Those that are only an icon or two letters, side by side. Only counts while `bar` is not `off` and `bar_style` is `pills` or `boxes`. | `on` or `off` | `on` |
| `bar_air` 🔨 | **Free room beside the middle.** Long names end before they come that close to the clock. Only counts while `bar` is `top` or `bottom` and `bar_style` is not `island`. | 0 to 20 percent; 0 means none | `6` |
| `bar_pad` 🔨 | **Space inside of parts.** Before and after its text; the usual depends on the style. Only counts while `bar` is not `off`. | 0 to 40 pixels; 0 means usual | `0` |
| `bar_radius` | **Round corners.** Of the pills, and of what the pointer is on. Only counts while `bar` is not `off` and `bar_style` is `pills` or `solid` or `island`. | 0 to 40 pixels; 0 means square | `8` |
| `bar_border` | **Border.** A line around the pills or the whole bar. Only counts while `bar` is not `off` and `bar_style` is `pills` or `island` or `solid`. | 0 to 6 pixels; 0 means none | `0` |
| `bar_border_colors` 🔨 | **Colors of the border.** Two or more run from one end of the bar to the other. Only counts while `bar` is not `off` and `bar_border` is not `0`. | text | *the accent colors* |
| `bar_colors` | **Color of the bar.** Two or more run from one end of the bar to the other. Only counts while `bar` is not `off`. | text | *the color of the theme* |
| `bar_text_colors` 🔨 | **Color of the text.** Pick one that can be read on the bar. Only counts while `bar` is not `off`. | text | *the color of the theme* |
| `bar_icon_colors` 🔨 | **Color of the icons.** Two or more run from one end of the bar to the other. Only counts while `bar` is not `off`. | text | *the accent color* |
| `bar_bold` | **Bold text.** Easier to read from far away. Only counts while `bar` is not `off`. | `on` or `off` | `off` |
| `bar_separator` | **Between the parts.** A letter or a few. Ideas: `\|`, `·`, `᛫`, `/`, `»`, `::`. Only counts while `bar` is not `off`. | anything you type | *nothing* |
| `bar_wheel` | **Mouse wheel.** On the rest of the bar. Workspaces, sound and light have their own. Only counts while `bar` is not `off`. | `workspaces`, `windows`, `volume`, `off` | `off` |

### What the parts show

| Key | What it does | Values | Usual |
|---|---|---|---|
| `apps_icon` | **Icon of the app menu.** One letter, or a word. Ideas: `❄`, `ᛟ`, `ᚱ`, `ᛉ`, `λ`, `◆`. Only counts while `bar` is not `off` and `part_apps` is not `off`. | anything you type | `❄` |
| `cpu_shows` | **Processor.** The graph, the number, or both. Only counts while `bar` is not `off` and `part_cpu` is not `off`. | `both`, `graph`, `number` | `both` |
| `graph_style` | **Style of the graph.** Letters get thicker when there is more to do. Only counts while `bar` is not `off` and `part_cpu` is not `off` and `cpu_shows` is not `number`. | `bars`, `blocks`, `dots`, `line`, `letters` | `bars` |
| `graph_length` 🔨 | **Length of the graph.** Each step is two seconds. Only counts while `bar` is `top` or `bottom` and `part_cpu` is not `off` and `cpu_shows` is not `number`. | 5 to 60 | `10` |
| `ram_shows` | **Memory.** In use, in use of all, in percent, or what is left. Only counts while `bar` is not `off` and `part_ram` is not `off`. | `used`, `total`, `percent`, `free` | `used` |
| `title_shows` | **Title.** The title of the window, the name of the app, or both. Only counts while `bar` is `top` or `bottom` and `part_title` is not `off`. | `title`, `app`, `both` | `title` |
| `title_length` 🔨 | **Longest title.** In letters; a longer one is cut. Only counts while `bar` is `top` or `bottom` and `part_title` is not `off`. | 10 to 200 | `60` |

### Workspaces and clock

| Key | What it does | Values | Usual |
|---|---|---|---|
| `bar_workspaces` | **Workspaces shown.** The others join when a window is on them. Only counts while `bar` is not `off` and `workspace_empty` is not `hidden`. | 1 to 10 | `5` |
| `workspace_marker` | **Mark of the current one.** It slides over when you go to another one. Only counts while `bar` is not `off`. | `block`, `line`, `frame`, `letter`, `dots` | `block` |
| `workspace_colors` 🔨 | **Colors of the workspaces.** The current one, those in use, and the empty ones. #ff9ec4 #ffffff #5a3a4c. Only counts while `bar` is not `off`. | text | *as in the theme* |
| `workspace_empty` | **Workspaces without windows.** A dot, their letter, or not there; whole words always show. Only counts while `bar` is not `off` and `workspace_marker` is not `dots` or `bar` is not `off` and `workspace_empty` is `hidden`. | `dot`, `letter`, `hidden` | `dot` |
| `workspace_size` 🔨 | **Room for each workspace.** More is easier to click on. Only counts while `bar` is not `off`. | 16 to 80 pixels | `26` |
| `workspace_letters` | **Names of the workspaces.** Ten letters, or names with spaces between. Ideas: `1234567890`, `ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾ`, `一二三四五六七八九十`, `ABCDEFGHIJ`, `●●●●●●●●●●`, `web chat code music`. Only counts while `bar` is not `off`. | anything you type | `1234567890` |
| `clock` | **Clock.** How the bar shows the date and the time. The same letters as `date` uses. Only counts while `bar` is `top` or `bottom`. | anything you type | `%a %d %b  %H:%M` |
| `clock_side` | **Clock on a side.** Each word is a line of its own. Ideas: `%H:%M %a %d`, `%H %M`, `%H:%M`, `%I:%M %p`, `%H %M %d.%m`. Only counts while `bar` is `left` or `right`. | anything you type | `%H:%M %a %d` |
| `sunday` | **Weeks begin on Sunday.** In the calendar of the clock. | `on` or `off` | `off` |
| `ime_shows` | **Input method shows.** The button that says how you type now. Only counts while `bar` is not `off` and `part_ime` is not `off`. | `letters`, `name`, `icon` | `letters` |
| `ime_names` | **Your words for them.** What the bar says instead of these letters. Such as en EN, vi Tiếng Việt. Only counts while `bar` is not `off` and `part_ime` is not `off` and `ime_shows` is not `icon`. | text | *as they are* |
| `tray_theme` | **Tray icons in one color.** They get the color of the text. Only counts while `bar` is not `off`. | `on` or `off` | `off` |
| `tray_size` 🔨 | **Size of tray icons.** The icons of the apps in the background. Only counts while `bar` is not `off` and `part_tray` is not `off`. | 10 to 40 pixels | `18` |

### Parts

In the window every part has a line of its own: left, middle, right or off. In the file they're the three lists `bar_left`, `bar_center` and `bar_right`.
A script can use the lines of the window: `runewm msg do set part_media right`. The names are `part_apps`, `part_workspaces`, `part_title`, `part_windows`, `part_clock`, `part_media`, `part_cpu`, `part_ram`, `part_temp`, `part_disk`, `part_traffic`, `part_tray`, `part_ime`, `part_language`, `part_volume`, `part_mic`, `part_network`, `part_bluetooth`, `part_brightness`, `part_battery`, `part_overview`, `part_tiling`, `part_notifications`, `part_window_mode`, `part_control`, `part_settings`, `part_power`.

### Order of the parts

| Key | What it does | Values | Usual |
|---|---|---|---|
| `bar_left` | **Left side.** The parts, one after the other. | text | `apps workspaces title` |
| `bar_center` | **Middle.** These stay in the middle of the screen. | text | `clock` |
| `bar_right` | **Right side.** These end at the right edge. | text | `media cpu ram tray ime language volume mic network bluetooth brightness battery notifications control settings power` |

### Single parts

| Key | What it does | Values | Usual |
|---|---|---|---|
| `part_icon` 🔨 | **Other icons.** The name of a part, and one or more letters. Such as `part_icon = volume ᛒ, or none to have no icon`. | can be there many times | *nothing* |
| `part_text` 🔨 | **Other texts.** The name of a part, and what it says, with {} for the usual. Such as `part_text = cpu CPU {}`. | can be there many times | *nothing* |
| `part_color` 🔨 | **Other colors.** The name of a part, then its icon, its text, what is behind. Such as `part_color = cpu #ff8899 #ffffff #402030`. | can be there many times | *nothing* |
| `part_click` 🔨 | **Other clicks.** A part, left, middle, right, up or down, and what a key can do. Up and down are the wheel. part_click = clock right run kitty -e calcurse. | can be there many times | *nothing* |

### Your own parts

| Key | What it does | Values | Usual |
|---|---|---|---|
| `module` 🔨 | **Your own parts.** A name, a number of seconds, and a command whose output is shown. | can be there many times | *nothing* |
| `module_click` 🔨 | **A click on your own parts.** The name of a part, and a command. Such as `module_click = disk dolphin /`. | can be there many times | *nothing* |

## Dock


### Dock

| Key | What it does | Values | Usual |
|---|---|---|---|
| `dock` | **Dock.** The apps you need, along one side of the screen. | `on` or `off` | `off` |
| `dock_items` | **What is in it.** Or drag things there, and pull out what you don't want. | text | `menu, terminal, files, browser, open, trash` |
| `dock_windows` | **Apps that are open.** Those that aren't always in the dock. | `all`, `here`, `off` | `all` |
| `dock_at` | **Side of the screen.** The bar can be on the same side. | `bottom`, `left`, `right`, `top` | `bottom` |
| `dock_align` | **Place on that side.** At one of its ends, or in the middle. | `start`, `middle`, `end` | `middle` |
| `dock_hide` | **Hide it.** It comes back when the mouse touches that side. | `never`, `windows`, `always` | `never` |
| `dock_open` | **It appears.** When you turn it on, and when it comes back. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `dock_close` | **It disappears.** Slide takes it behind the edge of the screen. Only counts while `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `dock_hide_after` 🔨 | **Hide it after.** How long the mouse may be away. Only counts while `dock_hide` is not `never`. | 0 to 3000 milliseconds; 0 means at once | `300` |

### Look of the dock

| Key | What it does | Values | Usual |
|---|---|---|---|
| `dock_icons` | **Icons.** Typed in colored letters, or as the apps drew them. | `letters`, `pictures`, `runes`, `signs` | `letters` |
| `dock_size` | **Size of the icons.** Smaller by themselves if there are too many. | 24 to 128 pixels | `48` |
| `dock_grow` | **Grow under the mouse.** 100% doesn't move at all. | 100 to 250 percent | `140` |
| `dock_look` | **Box around them.** The frame is the one your menus have. | `frame`, `plain`, `line`, `nothing` | `frame` |
| `dock_marks` | **Open apps have.** The app you are using gets the brighter one. | `dots`, `line`, `number`, `tile`, `off` | `dots` |
| `dock_names` | **Names.** Shown for what is under the mouse. | `on` or `off` | `on` |
| `dock_counts` | **Unread notifications.** How many you missed, in the corner of the icon. | `on` or `off` | `on` |
| `dock_space` 🔨 | **Room between icons.** From one to the next. | 0 to 40 pixels | `8` |
| `dock_gap` 🔨 | **Room to the edge.** Between the dock and the side of the screen. | 0 to 80 pixels | `6` |
| `dock_icon` 🔨 | **Your own icons.** The name of an app, letters, and colors if you like. Such as `dock_icon = Firefox ᚠ #ff8800`. | can be there many times | *nothing* |

### Using it

| Key | What it does | Values | Usual |
|---|---|---|---|
| `dock_start` | **While an app starts.** Until its window is there. | `hop`, `runes`, `off` | `hop` |
| `dock_again` | **Click on the app in front.** The first click always brings it to the front. | `next`, `hide`, `nothing` | `next` |

## Menus


### All menus

| Key | What it does | Values | Usual |
|---|---|---|---|
| `menu_row` 🔨 | **Height of a line.** More room makes lines easier to hit. | 22 to 80 pixels | `34` |
| `menu_mark` | **Marked line.** What shows the line that Enter would take. | `panel`, `line`, `letter`, `invert` | `panel` |
| `menu_letter` | **Letter in front of it.** One letter. Ideas: `›`, `»`, `>`, `▶`, `ᛏ`, `ᚱ`. Only counts while `menu_mark` is `letter`. | anything you type | `›` |
| `menu_frame` | **Frame of menus.** For menus, notifications and widgets with a frame. | `same`, `round`, `square`, `double`, `retro`, `own` | `same` |
| `menu_border` 🔨 | **Width of this frame.** How thick the line is. Only counts while `menu_frame` is `round` or `menu_frame` is `square`. | 1 to 8 pixels | `2` |
| `menu_radius` | **Corners of this frame.** How round they are. Only counts while `menu_frame` is `round`. | 0 to 40 pixels; 0 means sharp | `10` |
| `menu_frame_colors` 🔨 | **Colors of the frame.** One or more, and the way they go. #ff9ec4 #8be9fd 45deg. | text | *as around the windows* |
| `menu_dim` | **Darken the screen behind.** So that the menu stands out. | 0 to 95 percent; 0 means no | `45` |

### App menu

| Key | What it does | Values | Usual |
|---|---|---|---|
| `apps_view` | **Shown as.** Super+Space, or the first button of the bar. | `list`, `grid` | `list` |
| `apps_icons` | **Icons.** Rune tiles have the first letter of the app as a rune. | `off`, `runes`, `signs`, `pictures` | `off` |
| `apps_icon_size` | **Size of the icons.** In a list they are as big as the line. Only counts while `apps_view` is `grid`. | 24 to 160 pixels | `48` |
| `apps_columns` 🔨 | **Beside each other.** How many apps are in a row. Only counts while `apps_view` is `grid`. | 2 to 12 | `5` |
| `apps_rows` 🔨 | **Height.** As long as it fits on the screen. | 3 to 40 lines | `12` |
| `apps_width` 🔨 | **Width.** More room for long names, or for bigger icons. | 300 to 3000 pixels | `600` |
| `apps_at` | **Place.** Where on the screen it opens. | `middle`, `top`, `bottom`, `left`, `right`, `button` | `middle` |
| `apps_notes` | **What an app is.** A few words next to the name. Only counts while `apps_view` is `list`. | `on` or `off` | `off` |
| `apps_order` | **Order.** By name, or the ones you need the most first. | `name`, `often`, `last` | `name` |
| `apps_first` | **Always at the top.** Names of apps, with commas. | text | *none* |
| `apps_hidden` | **Never shown.** Names of apps, with commas. | text | *none* |
| `apps_more` | **What apps can do.** Lines of their own, such as a new private window. | `on` or `off` | `off` |

### Typing in the app menu

| Key | What it does | Values | Usual |
|---|---|---|---|
| `apps_sums` | **Sums.** Type 12*7 and press Enter to copy the result. | `on` or `off` | `on` |
| `apps_commands` | **Commands.** Begin with > to run anything, such as >htop. | `on` or `off` | `on` |
| `apps_prompt` | **Words in the empty field.** They go away as you type. Ideas: `Type to search`, `What now, {user}?`, `ᚱᚢᚾ`, `%H:%M`. | anything you type | *none* |
| `apps_web` | **Search the web.** When no app has that name, or after a ?. The address of a search, up to where the words go. Ideas: `https://duckduckgo.com/?q=`, `https://www.google.com/search?q=`, `https://www.startpage.com/do/search?q=`, `https://en.wikipedia.org/w/index.php?search=`, `https://wiki.archlinux.org/index.php?search=`, `https://www.youtube.com/results?search_query=`. | anything you type | *off* |

### Power menu

| Key | What it does | Values | Usual |
|---|---|---|---|
| `power_items` | **What is in it.** In this order. Some of lock, screen, suspend, hibernate, logout, restart, firmware and shutdown. Ideas: `lock suspend logout restart shutdown`, `restart shutdown`, `lock user screen suspend hibernate logout restart shutdown`, `lock logout restart firmware shutdown`. | anything you type | `lock user suspend logout restart shutdown` |
| `power_view` | **Side by side or a list.** How the choices are shown. | `row`, `list` | `row` |
| `power_look` | **Icons of the power menu.** Typed, drawn with lines, one big rune each, symbols, or your own. | `ascii`, `lines`, `runes`, `symbols`, `own` | `ascii` |
| `power_size` | **Size of the icons.** Of the big ones, side by side. Only counts while `power_view` is `row`. | 16 to 200 pixels | `80` |
| `power_colors` 🔨 | **Colors of the icons.** One, or more of them that go from the first to the last. #ff9ec4 #8be9fd. | text | *as in the theme* |
| `power_columns` 🔨 | **Beside each other.** The others go to the next line. Only counts while `power_view` is `row`. | 0 to 8; 0 means all | `0` |
| `power_names` | **Names below the icons.** Or only the icons. Only counts while `power_view` is `row`. | `on` or `off` | `on` |
| `power_labels` 🔨 | **Other names.** In the order of what is in it, with commas between them. Lock, Nap, Bye, Again, Off. | text | *the usual ones* |
| `power_title` | **A word above it.** Knows {user}, {host}, {up} and the codes of a clock. Ideas: `See you, {user}`, `Good bye`, `%H:%M`, `On for {up}`. | anything you type | *nothing* |
| `power_ask` | **Ask before it is too late.** Log out, restart and shut down need a second press. | `on` or `off` | `off` |
| `power_at` | **Place of the power menu.** Where on the screen it opens. | `middle`, `top`, `bottom`, `left`, `right`, `button` | `middle` |

### Icons of the power menu

| Key | What it does | Values | Usual |
|---|---|---|---|
| `power_lock` | **Icon of Lock.** Any letters, and \n where a new line begins. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_screen` | **Icon of Screen off.** Shown as big as the others, however many letters it has. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_suspend` | **Icon of Suspend.** The computer sleeps, and wakes up fast. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_hibernate` | **Icon of Hibernate.** The computer is off, and comes back with everything open. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_logout` | **Icon of Log out.** Ends RuneWM. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_user` | **Icon of Switch user.** Only there with RuneWM's login screen and two accounts. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_restart` | **Icon of Restart.** The computer starts again. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_firmware` | **Icon of Firmware.** The settings of the mainboard. Only counts while `power_look` is `own`. | text | *the usual one* |
| `power_shutdown` | **Icon of Shut down.** The computer is off. Only counts while `power_look` is `own`. | text | *the usual one* |

### List of windows

| Key | What it does | Values | Usual |
|---|---|---|---|
| `windows_view` | **Windows are shown as.** Alt+Tab goes through them. | `list`, `pictures` | `list` |
| `windows_size` | **Width of a picture.** Each one is a small live window. Only counts while `windows_view` is `pictures`. | 120 to 800 pixels | `300` |
| `windows_width` 🔨 | **Width of the list.** More room for long titles. Only counts while `windows_view` is `list`. | 300 to 3000 pixels | `760` |
| `windows_of` | **Which windows.** All there are, or those you see. | `all`, `workspace` | `all` |
| `windows_at` | **Place of the windows.** Where on the screen it opens. | `middle`, `top`, `bottom`, `left`, `right` | `middle` |

### Clipboard

| Key | What it does | Values | Usual |
|---|---|---|---|
| `clips` | **Copied texts to remember.** For Super+V, until you log out; never what is marked secret. | 0 to 200; 0 means none | `0` |
| `clips_rows` 🔨 | **Height of the list.** Delete takes the marked text out of it. Only counts while `clips` is not `0`. | 3 to 40 lines | `10` |
| `clips_width` 🔨 | **Width of the texts.** More room shows more of each text. Only counts while `clips` is not `0`. | 300 to 3000 pixels | `640` |
| `clips_at` | **Place of the list.** Where on the screen it opens. Only counts while `clips` is not `0`. | `middle`, `top`, `bottom`, `left`, `right` | `middle` |

## Control center


### Control center

| Key | What it does | Values | Usual |
|---|---|---|---|
| `control_shows` | **What is in it.** From the top to the bottom, Super+A opens it. Some of tiles, sliders, music, notifications and buttons. Ideas: `tiles sliders music notifications buttons`, `sliders tiles buttons`, `tiles buttons`, `music sliders tiles notifications buttons`, `buttons tiles sliders music notifications`. | anything you type | `tiles sliders music notifications buttons` |
| `control_style` | **Tiles look.** Boxes of letters, filled with color, or only the words. | `letters`, `filled`, `plain` | `letters` |
| `control_columns` | **Tiles beside each other.** More of them make the menu less high. | 1 to 6 | `2` |
| `control_notes` | **Notifications in it.** The newest ones; fewer if there is no room. | 0 to 10; 0 means none | `3` |
| `control_at` | **Place of the control center.** Below its button, or anywhere else. | `middle`, `top`, `bottom`, `left`, `right`, `button` | `button` |
| `control_title` | **Words above.** Knows {user}, {host}, {up} and the codes of a clock. Ideas: `Control center`, `Hello, {user}`, `%H:%M`, `%A, %d %B`, `On for {up}`. | anything you type | `Control center` |
| `control_width` 🔨 | **Width of the menu.** More room for long names. | 300 to 1200 pixels | `520` |

### Tiles

| Key | What it does | Values | Usual |
|---|---|---|---|

### Order, sliders and buttons

| Key | What it does | Values | Usual |
|---|---|---|---|
| `control_tiles` 🔨 | **Order of the tiles.** From left to right, then the next line. | text | `network bluetooth quiet night awake mode snow windows` |
| `control_sliders` | **Sliders.** Only those your computer has are shown. Some of volume, mic and brightness. Ideas: `volume mic brightness`, `volume`, `volume brightness`, `brightness volume mic`, `volume mic`. | anything you type | `volume mic brightness` |
| `control_buttons` | **Buttons.** The last row; everything that can be a tile. The same words as in control_tiles. Ideas: `settings lock power`, `lock power`, `settings screenshot lock power`, `color screenshot clipboard overview`, `settings lock screen power`. | anything you type | `settings lock power` |

### Your own tiles

| Key | What it does | Values | Usual |
|---|---|---|---|
| `tile` 🔨 | **Your own tiles.** A name, one letter, and what a key can do. Such as `tile = Steam ᛋ run steam. A _ in the name is a space. With set and toggle it shows what is on`. | can be there many times | *nothing* |

## Account


### You

| Key | What it does | Values | Usual |
|---|---|---|---|
| `account_name` | **Your name.** Other programs and the login screen use it, too. | text | *live, not in the file* |
| `nickname` | **Nickname.** What RuneWM calls you, such as on the lock screen. | text | *your name* |
| `account_picture` | **Your picture.** Stands for you when you log in or unlock. | one of the drawings (see [Wallpaper and Snow](Wallpaper-and-Snow.md)), or a file | *live, not in the file* |

### Logging in

| Key | What it does | Values | Usual |
|---|---|---|---|
| `login_screen` | **RuneWM's login screen.** From the next start on. Off brings back the one before. | `on` or `off` | *live, not in the file* |
| `login_look` | **Look of the login screen.** Yours is what your desktop looks like now. | `usual`, `mine` | *live, not in the file* |
| `auto_login` | **Log in without a password.** Whoever turns the computer on is in, so better only at home. | `on` or `off` | *live, not in the file* |

## Lock screen


### Lock screen

| Key | What it does | Values | Usual |
|---|---|---|---|
| `lock` | **Lock screen.** Super+L starts it. RuneWM has one of its own. | `own`, or a command | `own` |
| `lock_after` | **Lock after.** Minutes without a key or the mouse. Films don't count. | 0 to 1440 minutes; 0 means never | `0` |
| `lock_grace` | **No password for the first.** When it locked by itself and you come right back. Only counts while `lock` is `own` and `lock_after` is not `0`. | 0 to 120 seconds; 0 means not at all | `0` |
| `lock_off` | **Screen off when locked, after.** Sooner than usual, as nobody is there anyway. | 0 to 60 minutes; 0 means as usual | `0` |
| `lock_sleep` | **Lock before sleep.** So it is locked when you open the lid again. | `on` or `off` | `off` |

### How it looks

| Key | What it does | Values | Usual |
|---|---|---|---|
| `lock_wallpaper` | **Wallpaper.** The one you have, or another one just for this. Only counts while `lock` is `own`. | a command | `same` |
| `lock_dim` | **Darker by.** So the letters in front stand out. Only counts while `lock` is `own`. | 0 to 100 percent | `35` |
| `lock_place` | **Place of the password.** Where on the screen it is. A corner or a side, or percent from the left and the top such as 50,62. Ideas: `topleft`, `top`, `topright`, `left`, `middle`, `right`. Only counts while `lock` is `own`. | anything you type | `50,66` |
| `lock_face` | **What stands for you.** Your picture from the accounts, or the rune of your name. Only counts while `lock` is `own`. | `picture`, `rune`, `off` | `picture` |
| `lock_text` | **Words below your name.** Knows {user}, {host}, {up} and the codes of a clock. Ideas: `Welcome back`, `On for {up}`, `{host}`, `ᚹᛖᛚᚲᛟᛗᛖ`. Only counts while `lock` is `own`. | anything you type | *nothing* |
| `lock_title` 🔨 | **Words on the frame.** Like the title of a window. Ideas: `{host}`, `ᚱᚢᚾᛖ`, `Speak, friend, and enter`. Only counts while `lock` is `own`. | anything you type | *nothing* |
| `lock_power` | **Sleep, restart, shut down.** Small buttons below the password. Only counts while `lock` is `own`. | `on` or `off` | `on` |

### Password

| Key | What it does | Values | Usual |
|---|---|---|---|
| `lock_mask` | **Each letter becomes.** Random runes, or letters you like. Nothing hides its length, too. Ideas: `runes`, `•`, `*`, `█`, `ᚠᚢᚦᚨᚱᚲ`, `nothing`. Only counts while `lock` is `own`. | anything you type | `runes` |

### Clock on the lock screen

| Key | What it does | Values | Usual |
|---|---|---|---|
| `lock_clock_place` | **Place.** Where it stands, or off. A corner or a side, or percent from the left and the top such as 50,62. Ideas: `off`, `topleft`, `top`, `topright`, `left`, `middle`. Only counts while `lock` is `own`. | anything you type | `50,14` |
| `lock_clock` | **Digits.** What the time is made of. Only counts while `lock` is `own` and `lock_clock_place` is not `off`. | `blocks`, `runes`, `digits`, `lines`, `hands`, `binary`, `plain` | `blocks` |
| `lock_clock_size` | **Size.** It gets smaller by itself where there is no room. Only counts while `lock` is `own` and `lock_clock_place` is not `off` and `lock_clock` is `blocks` or `digits` or `runes`. | 1 to 4 times | `2` |
| `lock_clock_text` 🔨 | **Time.** The codes of a clock. Ideas: `%H:%M`, `%H:%M:%S`, `%I:%M`. Only counts while `lock` is `own` and `lock_clock_place` is not `off`. | anything you type | `%H:%M` |
| `lock_clock_date` | **Date.** Stands below the time. Ideas: `%A, %d %B`, `%A`, `%d.%m.%Y`, `Week %V`. Only counts while `lock` is `own` and `lock_clock_place` is not `off`. | anything you type | `%A, %d %B` |

### When a program needs your password

| Key | What it does | Values | Usual |
|---|---|---|---|
| `ask` | **Who asks for it.** RuneWM itself, or another program such as KDE's. | `own`, `other` | `own` |
| `ask_place` | **Where it asks.** Where on the screen the window is. A corner or a side, or percent from the left and the top such as 50,62. Ideas: `topleft`, `top`, `topright`, `left`, `middle`, `right`. Only counts while `ask` is `own`. | anything you type | `50,45` |
| `ask_dim` | **Desktop behind it darker by.** So nothing takes your eyes off the question. Only counts while `ask` is `own`. | 0 to 100 percent | `45` |
| `ask_sign` | **Sign above the question.** A rune, a symbol or a word. The usual one stands for protection. Ideas: `ᛉ`, `ᚦ`, `ᚱ`, `u{f033e}`. Only counts while `ask` is `own`. | anything you type | `ᛉ` |
| `ask_title` 🔨 | **Words on its frame.** Like the title of a window. Ideas: `Who goes there?`, `ᛉ`, `{host}`. Only counts while `ask` is `own`. | anything you type | *nothing* |
| `ask_open` 🔨 | **The question comes.** How the window opens; same is like a menu. Only counts while `ask` is `own` and `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `ask_close` 🔨 | **The question goes.** How the window closes; same is like a menu. Only counts while `ask` is `own` and `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |

### Coming and going

| Key | What it does | Values | Usual |
|---|---|---|---|
| `lock_open` | **The lock comes.** How it covers the desktop. Only counts while `lock` is `own` and `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `lock_close` | **The lock goes.** What the right password does. Only counts while `lock` is `own` and `animations` is `on` and `calm` is `off`. | `same`, `runes`, `unroll`, `glitch`, `pop`, `slide`, `fade`, `own`, `off` | `same` |
| `lock_from` | **Where it begins.** Which part of the screen is first. Only counts while `lock` is `own` and `animations` is `on` and `calm` is `off`. | `auto`, `center`, `edges`, `left`, `right`, `top`, `bottom`, `topleft`, `topright`, `bottomleft`, `bottomright`, `doors`, `curtain`, `pointer`, `random` | `auto` |
| `lock_time` 🔨 | **Time it takes.** 1000 ms are one second. Only counts while `lock` is `own` and `animations` is `on` and `calm` is `off`. | 0 to 3000 milliseconds | `520` |

## Screen


### Screen

| Key | What it does | Values | Usual |
|---|---|---|---|
| `resolution` | **Resolution.** How many pixels the screen shows. Best, or a size such as 1920x1080. | `best`, or a size such as `1920x1080` | `best` |
| `refresh` | **Refresh rate.** New pictures per second; more looks smoother. Best, or a number of hertz. | `best`, or a number of hertz | `best` |
| `scale` | **Size of everything.** 2 makes text and windows twice as big. | 0.5 to 4 times | `1` |
| `rotate` | **Rotation.** For a screen that stands on its side. | `0`, `90`, `180`, `270` | `0` |

### Light

| Key | What it does | Values | Usual |
|---|---|---|---|
| `brightness` | **Brightness.** Lower is easier on the eyes at night. | 10 to 100 percent | `100` |
| `night` | **Night light.** Less blue light in the evening, easier on the eyes. On, off, or a time such as 20:00-07:00. Ideas: `off`, `on`, `20:00-07:00`, `22:00-06:00`. | anything you type | `off` |
| `warmth` | **Warmth.** Lower is warmer; a light bulb has about 2700 K. Only counts while `night` is not `off`. | 1000 to 6500 kelvin | `4000` |

### When you are away

| Key | What it does | Values | Usual |
|---|---|---|---|
| `screen_off` | **Screen off after.** Films and games keep it on. | 0 to 1440 minutes; 0 means never | `0` |
| `suspend_after` | **Sleep after.** The computer sleeps until you wake it. | 0 to 1440 minutes; 0 means never | `0` |

### Save power

| Key | What it does | Values | Usual |
|---|---|---|---|
| `save_power` | **Save power.** Snow, moving wallpapers and the light on frames stand still. | `never`, `battery`, `always` | `never` |

### Magnifier

| Key | What it does | Values | Usual |
|---|---|---|---|
| `zoom_step` 🔨 | **One step.** Hold Super and Ctrl and turn the wheel, or press Super and =. | 5 to 200 percent | `25` |
| `zoom_most` 🔨 | **Biggest.** It doesn't get closer than this. | 2 to 30 times | `10` |
| `zoom_sharp` 🔨 | **Sharp pixels.** Off makes them soft, which is nicer for pictures. | `on` or `off` | `on` |

### Color picker

| Key | What it does | Values | Usual |
|---|---|---|---|
| `pick_as` | **Copy colors as.** Press Super+Shift+C and click on any color on the screen. | `hex`, `plain`, `rgb`, `hsl` | `hex` |

### Screenshots

| Key | What it does | Values | Usual |
|---|---|---|---|
| `shots_save` | **Save them.** As a file, in the folder below. | `on` or `off` | `on` |
| `shots_folder` | **Folder.** It is made if it isn't there yet. A path such as ~/Pictures/Shots. Only counts while `shots_save` is `on`. | text | *Screenshots, in your pictures* |
| `shots_name` 🔨 | **File name.** Letters after a % stand for the date and the time. As for the program date. Ideas: `%Y-%m-%d_%H-%M-%S`, `Screenshot %d-%m-%Y %H.%M.%S`, `shot-%s`. Only counts while `shots_save` is `on`. | anything you type | `%Y-%m-%d_%H-%M-%S` |
| `shots_copy` | **Copy them.** So you can paste them right away. | `on` or `off` | `on` |
| `shots_pointer` | **With the pointer.** The arrow of the mouse is in the picture, too. | `on` or `off` | `off` |
| `shots_delay` | **Wait before.** Time to open a menu that should be in the picture. | 0 to 30 seconds; 0 means no | `0` |
| `shots_note` | **Say when it is done.** A notification with the name of the file. | `on` or `off` | `on` |
| `shots_then` 🔨 | **Open with.** A program to draw on it, right after it was taken. Ideas: `satty -f`, `swappy -f`, `gimp`. | anything you type | *nothing* |

## Sound


### Speakers

| Key | What it does | Values | Usual |
|---|---|---|---|
| `speakers` | **Speakers.** Where the sound comes out. | picked in the settings window | *live, not in the file* |
| `speakers_volume` | **Volume.** The volume keys change it too. | 0 to 100 percent; 0 means silent | *live, not in the file* |
| `volume_most` | **Loudest.** The keys and the wheel stop here; over 100 can sound bad. | 20 to 150 percent | `100` |

### Microphone

| Key | What it does | Values | Usual |
|---|---|---|---|
| `microphone` | **Microphone.** What programs listen to. | picked in the settings window | *live, not in the file* |
| `microphone_volume` | **Microphone volume.** How loud others hear you. | 0 to 100 percent; 0 means silent | *live, not in the file* |

### Sounds of the desktop

| Key | What it does | Values | Usual |
|---|---|---|---|
| `sound_note` | **A notification comes.** Not while you don't want to be disturbed. The name of a sound in ~/.local/share/sounds, or a path. | `off`, the name of a sound, or a file | `off` |
| `sound_warning` | **A warning comes.** Such as an empty battery. A name or a path. | `off`, the name of a sound, or a file | `off` |
| `sound_shot` | **A screenshot is taken.** Like the click of a camera. A name or a path. | `off`, the name of a sound, or a file | `off` |
| `sound_volume` | **The volume changes.** So you hear how loud it is now. A name or a path. | `off`, the name of a sound, or a file | `off` |
| `sound_welcome` | **You log in.** When the desktop is ready. A name or a path. | `off`, the name of a sound, or a file | `off` |
| `sounds_loud` | **How loud they are.** Compared to everything else. | 5 to 100 percent | `60` |

## Notifications


### Notifications

| Key | What it does | Values | Usual |
|---|---|---|---|
| `notes` | **Place.** Where notifications show up. | `topright`, `top`, `topleft`, `bottomright`, `bottom`, `bottomleft` | `topright` |
| `notes_style` | **Style.** A line has everything side by side, and cuts what is too long. | `card`, `small`, `line` | `card` |
| `notes_width` | **Width.** More fits on a wide one. | 240 to 1000 pixels | `400` |
| `notes_lines` | **Lines of text.** Longer messages are cut. Only counts while `notes_style` is not `line`. | 1 to 20 | `5` |
| `notes_picture` | **Pictures.** The icon or the photo that comes with a message. | `off`, `picture`, `letters` | `off` |
| `notes_newest_first` | **Newest one first.** Or a new one comes after those that are there. | `on` or `off` | `off` |
| `notes_click` | **A click on one.** Opens what it is about, or only takes it away. | `open`, `close` | `open` |
| `notes_colors` 🔨 | **Colors.** Of the name of the app, and of a warning. #ff9ec4 #ff6b6b. | text | *as in the theme* |
| `notes_most` 🔨 | **At most at once.** The oldest one makes room for a new one. | 1 to 20 | `20` |
| `notes_group` | **One for each app.** A new message takes the place of the last one of that app. | `on` or `off` | `off` |
| `notes_gap` 🔨 | **Space between them.** From one notification to the next. | 0 to 60 pixels; 0 means as windows | `0` |
| `notes_margin` 🔨 | **Distance from the edge.** From the side of the screen, and from the bar. | 0 to 200 pixels; 0 means as windows | `0` |

### Time

| Key | What it does | Values | Usual |
|---|---|---|---|
| `notes_time` | **Time on screen.** Unless the program wants something else. | 1 to 120 seconds | `6` |
| `notes_own_time` 🔨 | **Programs may choose the time.** Off treats all of them the same. | `on` or `off` | `on` |
| `notes_warn_time` | **Warnings stay for.** Things that can't wait, such as an empty battery. | 0 to 600 seconds; 0 means always | `0` |
| `notes_wait` | **Wait while you read.** They stay as long as the pointer is on one. | `on` or `off` | `on` |
| `notes_countdown` | **Time that is left.** A line that gets shorter, or letters that run out. | `off`, `line`, `letters` | `off` |

### Quick display

| Key | What it does | Values | Usual |
|---|---|---|---|
| `quick` | **Show it.** After a key for the volume or the light, for a moment. | `auto`, `on`, `off` | `auto` |
| `quick_for` 🔨 | **What it shows.** Volume, mic, brightness, language, caps and workspace. Some of the words volume, mic, brightness, language, caps and workspace. Only counts while `quick` is not `off`. | text | `volume mic brightness language` |
| `quick_at` | **Place.** It stands upright at the left and at the right. Only counts while `quick` is not `off`. | `bottom`, `top`, `middle`, `left`, `right` | `bottom` |
| `quick_style` | **Style.** Runes light up one after the other. Only counts while `quick` is not `off`. | `blocks`, `line`, `runes`, `number` | `blocks` |
| `quick_letters` | **Its letters.** A full one, and an empty one. Ideas: `█░`, `▮▯`, `●○`, `■□`, `◆◇`, `=-`. Only counts while `quick` is not `off` and `quick_style` is `blocks`. | anything you type | `█░` |
| `quick_length` 🔨 | **Length.** In letters. Only counts while `quick` is not `off` and `quick_style` is not `number`. | 6 to 60 | `20` |
| `quick_words` | **Number beside it.** Such as 45%. Only counts while `quick` is not `off` and `quick_style` is not `number`. | `on` or `off` | `on` |
| `quick_colors` 🔨 | **Colors of the display.** From its beginning to its end. Only counts while `quick` is not `off` and `quick_style` is not `number`. | text | *the accent colors* |
| `quick_time` | **Time on screen.** It starts again with every key. Only counts while `quick` is not `off`. | 0.5 to 10 seconds | `1.5` |

### Do not disturb

| Key | What it does | Values | Usual |
|---|---|---|---|
| `quiet` | **Do not disturb.** Only warnings come through. | `on` or `off` | `off` |
| `quiet_hours` | **Every day.** Quiet between these times. Off, on, or a time such as 22:00-07:00. Ideas: `off`, `22:00-07:00`, `23:00-08:00`, `08:00-17:00`. | anything you type | `off` |
| `quiet_fullscreen` | **In fullscreen.** Nothing pops up over a game or a film. | `on` or `off` | `off` |
| `quiet_apps` | **Apps that stay silent.** Their names, with commas; you still find them in the bar. | text | *none* |

## Mouse


### Mouse

| Key | What it does | Values | Usual |
|---|---|---|---|
| `mouse_speed` | **Pointer speed.** From -1, very slow, to 1, very fast. | -1 to 1; 0 means normal | `0` |
| `mouse_accel` | **Acceleration.** Quick moves go further; many players turn it off. | `on` or `off` | `on` |
| `left_handed` | **Left-handed.** Swaps the left and the right button. | `on` or `off` | `off` |
| `scroll_speed` | **Scroll speed.** 2 scrolls twice as far. | 0.1 to 10 times | `1` |
| `natural_scroll` | **Natural scrolling.** The page follows your finger, as on a phone. | `on` or `off` | `off` |
| `middle_click` | **Both buttons are the middle one.** For a mouse without a wheel to press. | `on` or `off` | `off` |
| `scroll_button` | **Hold a button to scroll.** Move the mouse to scroll while you hold it. | `off`, `middle`, `back`, `forward` | `off` |

### Touchpad

| Key | What it does | Values | Usual |
|---|---|---|---|
| `touchpad` | **Touchpad.** It can rest while a mouse is plugged in. | `on`, `off`, `alone` | `on` |
| `touchpad_speed` | **Pointer speed on the touchpad.** From -1, very slow, to 1, very fast. | -1 to 1; 0 means normal | `0` |
| `touchpad_scroll` | **Scroll speed on the touchpad.** 2 scrolls twice as far. | 0.1 to 10 times | `1` |
| `touchpad_scroll_with` | **Scroll with.** Two fingers anywhere, or one along the right edge. | `fingers`, `edge` | `fingers` |
| `touchpad_tap` | **Tap to click.** A tap is a click, a tap with two fingers a right click. | `on` or `off` | `on` |
| `touchpad_natural` | **Natural scrolling on the touchpad.** The page follows your fingers, as on a phone. | `on` or `off` | `on` |
| `touchpad_typing` | **Touchpad rests while you type.** So the hand on it does nothing by accident. | `on` or `off` | `on` |
| `touchpad_click` | **Right click with.** For touchpads that can be pressed down. | `usual`, `areas`, `fingers` | `usual` |
| `touchpad_drag` | **Tap and hold to drag.** Tap twice, stay on it the second time, and move. Only counts while `touchpad_tap` is `on`. | `on` or `off` | `on` |
| `touchpad_drag_lock` | **Keep dragging.** Lift the finger for a moment without dropping it. Only counts while `touchpad_tap` is `on` and `touchpad_drag` is `on`. | `on` or `off` | `off` |

### Swipes with three fingers

| Key | What it does | Values | Usual |
|---|---|---|---|
| `swipe3_left` | **To the left.** Workspaces and the overview follow your fingers. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | `workspace next` |
| `swipe3_right` | **To the right.** Three fingers on the touchpad, moved to the right. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | `workspace previous` |
| `swipe3_up` | **Up.** Three fingers on the touchpad, moved up. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | `overview` |
| `swipe3_down` | **Down.** Three fingers on the touchpad, moved down. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | `desktop` |

### Swipes with four fingers

| Key | What it does | Values | Usual |
|---|---|---|---|
| `swipe4_left` | **Four to the left.** Four fingers on the touchpad, moved to the left. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |
| `swipe4_right` | **Four to the right.** Four fingers on the touchpad, moved to the right. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |
| `swipe4_up` | **Four up.** Four fingers on the touchpad, moved up. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |
| `swipe4_down` | **Four down.** Four fingers on the touchpad, moved down. Anything a shortcut can do, such as desktop, apps or run firefox. Ideas: `overview`, `desktop`, `windows`, `apps`, `settings`, `lock`. | anything you type | *nothing* |
| `swipe_length` 🔨 | **Length of a swipe.** How far your fingers go until it counts. | 20 to 600 pixels | `100` |

### Pointer

| Key | What it does | Values | Usual |
|---|---|---|---|
| `cursor` | **Pointer theme.** What the mouse pointer looks like. | the name of a pointer theme | *what your system uses* |
| `cursor_size` | **Pointer size.** Bigger is easier to find. | 8 to 256 pixels | *what your system uses, or 24* |
| `cursor_hide` | **Hide the pointer after.** Until the mouse moves again. | 0 to 600 seconds; 0 means never | `0` |
| `cursor_shake` | **Shake to find it.** Shake the mouse and the pointer is this much bigger. Only counts while `animations` is `on` or `cursor_shake` is not `0`. | 0 to 10 times; 0 means off | `0` |

### Rune trail

| Key | What it does | Values | Usual |
|---|---|---|---|
| `cursor_trail` | **Letters behind the pointer.** They fade away, and games and films don't get them. Ideas: `ᚠᚢᚦᚨᚱᚲ`, `❄ * ·`, `✦ ✧ ·`, `♥ ♡`, `01`. | anything you type | *none* |
| `cursor_trail_way` | **They.** The way of each letter after the pointer has left it. Only counts while `cursor_trail` is set. | `fall`, `rise`, `burst`, `stay` | `fall` |
| `cursor_trail_size` 🔨 | **Size of the letters.** 1 is as big as normal text. Only counts while `cursor_trail` is set. | 0.5 to 4 times | `1` |
| `cursor_trail_colors` 🔨 | **Colors of the trail.** One or more, each letter takes one. Only counts while `cursor_trail` is set. | text | *the accent color* |
| `cursor_trail_time` 🔨 | **They last.** Until a letter is gone. Only counts while `cursor_trail` is set. | 100 to 5000 milliseconds | `700` |

## Keyboard


### Keyboard

| Key | What it does | Values | Usual |
|---|---|---|---|
| `keyboard` | **Layout.** Type two with a comma to have both, such as us,vn. One or more, such as us,vn. | XKB layouts, with commas | `us` |
| `keyboard_options` | **Special keys.** What Caps Lock does, or which keys change the layout. Options of XKB, such as caps:escape,grp:alt_shift_toggle. | XKB options, with commas | *nothing* |
| `numlock` | **Num Lock at the start.** The number block types numbers right away. | `on` or `off` | `off` |
| `repeat_delay` | **Key repeat starts after.** How long a key is held down before it repeats. | 100 to 2000 milliseconds | `250` |
| `repeat_rate` | **Key repeat speed.** Letters per second while a key is held down. | 1 to 200 a second | `40` |

## Shortcuts


### Shortcuts

| Key | What it does | Values | Usual |
|---|---|---|---|
| `bind` | **Shortcuts.** Click the keys to change them. | can be there many times | [Keybindings](Keybindings.md) |

## Programs


### Your programs

| Key | What it does | Values | Usual |
|---|---|---|---|
| `terminal` | **Terminal.** Super+Enter opens it. | a command | the first one you have of kitty, foot, alacritty, ghostty, wezterm, konsole, gnome-terminal, xterm |
| `browser` | **Browser.** Super+W opens it. | a command | the first one you have of chromium, firefox, brave, google-chrome-stable, zen-browser, librewolf, vivaldi |
| `files` | **File manager.** Super+E opens it. | a command | the first one you have of dolphin, nautilus, thunar, nemo, pcmanfm-qt, pcmanfm |

### Started with the desktop

| Key | What it does | Values | Usual |
|---|---|---|---|
| `start` | **Started with the desktop.** They start together with RuneWM. As many as you like. | can be there many times | Fcitx and a password prompt, if they are installed |
| `start_apps` | **Apps that ask for it.** Such as a chat with "start at login" turned on. | `on` or `off` | `on` |

### Variables for programs

| Key | What it does | Values | Usual |
|---|---|---|---|
| `env` 🔨 | **Variables for programs.** NAME=value, for everything that is started from here. Such as EDITOR=nano. | can be there many times | *nothing* |

### When something happens

| Key | What it does | Values | Usual |
|---|---|---|---|
| `on` 🔨 | **When something happens.** An event and a command. | can be there many times | *nothing* |

## Rules


### Rules for windows

| Key | What it does | Values | Usual |
|---|---|---|---|
| `rule` 🔨 | **Rules for windows.** What happens to the windows of a program as they open. | can be there many times | *nothing* |

## What isn't on this page

- `include` and `$words` belong to the file, not to the settings: [Configuration Files](Configuration-Files.md).
- `opacity` for one window, `float`, `size` and the rest of what rules can do: [Window Rules](Window-Rules.md).

