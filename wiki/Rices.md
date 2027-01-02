[RuneWM](../README.md) › [Wiki](README.md) › **Rices**

# Rices

Eight whole desktops. Each one is a file. They're all loaded and photographed by a script, so what you see is what you get.

**How to use one:** save it as `~/.config/runewm/look.conf` and put this into `~/.config/runewm/config`:

```
include = look.conf
```

To try the next one, change the file. Your shortcuts and programs stay as they are. A line in your own config that comes **after** the `include` wins over it, so put
the `include` at the end, or take your old look out first.

The pictures with loose windows were taken with `window_mode = free`. Tiles have no buttons in the title.

Found one? Now change it. [Ricing Guide](Ricing-Guide.md) explains what each line does.

| | |
|---|---|
| [![Winter](images/rice-winter.webp)](#winter)<br>**Winter** | [![Sakura](images/rice-sakura.webp)](#sakura)<br>**Sakura** |
| [![Futhark](images/rice-futhark.webp)](#futhark)<br>**Futhark** | [![Phosphor](images/rice-phosphor.webp)](#phosphor)<br>**Phosphor** |
| [![Amber](images/rice-amber.webp)](#amber)<br>**Amber** | [![Paper](images/rice-paper.webp)](#paper)<br>**Paper** |
| [![Nothing](images/rice-nothing.webp)](#nothing)<br>**Nothing** | [![Control room](images/rice-control-room.webp)](#control-room)<br>**Control room** |

## Winter

The mountains, a lot of snow, and a clock that is written in runes.

![Winter](images/rice-winter.webp)

```
theme = yuki
wallpaper = mountains
snow_amount = 140
snow_letters = ❄ · * ·

frame = round
radius = 14
border = 1
frame_colors = #ffffff90 #9fd8ff60 90deg
frame_colors_inactive = #ffffff30
gaps = 14
gaps_out = 6
shadow = 40
shadow_strength = 45

widget_clock = bottomright
widget_clock_style = runes
widget_frame = none
icons = off

bar_margin = 10
bar_opacity = 55
bar_height = 38
```

## Sakura

Petals instead of snow, and numbers that count 一二三.

![Sakura](images/rice-sakura.webp)

```
theme = sakura
wallpaper = stars
snow = on
snow_letters = ✿ ❀ · ·
snow_amount = 90
snow_speed = 0.6
letters = 花桜春風月雪
signature = 花見

frame = round
radius = 20
border = 2
gaps = 12
shadow = 30
shadow_color = #ff9ec4
shadow_strength = 30
buttons = dots
buttons_side = left
title = center

bar_margin = 8
workspace_letters = 一二三四五六七八九十
clock = %m月%d日  %H:%M
curve = 0.34 1.3 0.64 1
```

## Futhark

Gold and dried blood. The runes of the Elder Futhark are the workspaces, the windows and the weather.

![Futhark](images/rice-futhark.webp)

```
theme = gruvbox
background = #14110d
accent = #e2b04a
accent2 = #b5362c
wallpaper = runes
snow = on
snow_letters = ᚠ ᚱ ᛟ ᛏ
snow_amount = 40
snow_speed = 0.5
letters = ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾᛁᛃᛇᛈᛉᛊᛏᛒᛖᛗᛚᛜᛞᛟ
signature = ᛏ

frame = own
frame_text = ᛭─᛭│᛭─᛭│
gaps = 0
title_text = « {app} ᛫ {title} »
title = center
buttons = text
button_text = ᛚ ᛟ ᚷ

workspace_letters = ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾ
clock = ᛏ %H:%M ᛏ
bar_center = clock
```

> The runes on the buttons are ᛚ, ᛟ and ᚷ. Which one closes the window? You learn that quickly.

## Phosphor

An old green monitor, with bent glass and all. It needs the shader below as `~/.config/runewm/crt.frag`.

![Phosphor](images/rice-phosphor.webp)

```
theme = phosphor
wallpaper = mountains
wallpaper_dim = 45
background = #020603
snow = off
letters = ░▒▓█
runes_pattern = blinds

frame = own
frame_text = ┌─┐│┘─└│
gaps = 0
shadow = 0
title_text = > {app}: {title}_
buttons = text
button_text = [-] [+] [x]

bar_style = slim
workspace_letters = 0123456789
clock = [ %H:%M:%S ]
switch = runes
screen_shader = crt.frag
```

`crt.frag`:

```glsl
// an old tube: bent glass, lines, a little glow
vec4 own(vec2 at, vec2 size, float t) {
    vec2 p = at / size * 2.0 - 1.0;
    p *= 1.0 + 0.018 * dot(p.yx, p.yx);
    vec2 q = (p * 0.5 + 0.5) * size;
    vec3 c = pic(q).rgb;
    c += (pic(q + vec2(2.0, 0.0)).rgb + pic(q - vec2(2.0, 0.0)).rgb) * 0.12;
    c *= 0.86 + 0.14 * sin(q.y * 3.14159 * 0.5);
    c *= 1.0 - 0.28 * dot(p, p) * 0.5;
    return vec4(c, 1.0);
}
```

> Your terminal in green too: `foreground #7dff9e`, `background #040a06`.

## Amber

The other old monitor. Double lines, the bar at the bottom, and nothing swings.

![Amber](images/rice-amber.webp)

```
theme = amber
wallpaper = runes
snow = off

frame = retro
frame_text = ╔═╗║╝═╚║
gaps = 0
shadow = 0
title = center
title_text = ╡ {title} ╞
buttons = text
button_text = ▁ ▢ ✕

bar = bottom
bar_style = slim
clock = %A %d %B, %H:%M
open = slide
close = fade
curve = 0 0 1 1
```

## Paper

Ink on paper. For bright rooms and for people who are done with dark mode.

![Paper](images/rice-paper.webp)

```
theme = paper
wallpaper = plain
snow = off
signature =

frame = square
border = 1
frame_colors = #2f2a24
frame_colors_inactive = #c3b69e
gaps = 20
gaps_out = 10
shadow = 0
buttons = off
title_text = {title}

bar_style = solid
bar_opacity = 0
bar_left = workspaces
bar_center =
bar_right = clock
clock = %H:%M
open = fade
close = fade
switch = fade
speed = 1.6
```

> Apps have to be light as well, or it looks like ink that was spilled.

## Nothing

No bar, no titles, no gaps, no movement. Only your work, and a thin line that says where you are.

![Nothing](images/rice-nothing.webp)

```
theme = nord
wallpaper = plain
snow = off
signature =

frame = square
border = 1
gaps = 0
shadow = 0
title = off
buttons = off

bar = off
open = off
close = off
switch = off
move_time = 90
```

> `Super+Space` starts apps, `Super+comma` gets you out of here.

## Control room

Everything you could want to know, all the time.

![Control room](images/rice-control-room.webp)

```
theme = mocha
wallpaper = stars
snow = off

frame = round
radius = 6
gaps = 6
frame_colors = #a6e3a1 #94e2d5 90deg
shadow = 12
title_text = {ws} ᛫ {app}

bar_style = solid
bar_height = 34
module = load 5 cut -d' ' -f1-3 /proc/loadavg
module = disk 60 df -h --output=avail / | tail -1
module = up 60 uptime -p | sed 's/up //; s/ hours\?/h/; s/ minutes\?/m/; s/,//g'
module_click = load kitty btop
bar_left = apps workspaces title
bar_center = up
bar_right = load disk cpu ram volume clock settings power
clock = %H:%M:%S
```

> The parts of the bar are plain commands. [The Bar](The-Bar.md) has more of them.
