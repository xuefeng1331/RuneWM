[RuneWM](../README.md) › [Wiki](README.md) › **Looks**

# Looks

A **look** is everything about how your desktop is dressed, in one go: colors, wallpaper, frames, bar, menus, icons, movements. They're the first page of the settings.
Click one and you're wearing it.

## The eleven that are there

`yuki` (the usual one), `winter`, `sakura`, `futhark`, `northern lights`, `deep sea`, `phosphor`, `amber`, `paper`, `control room` and `nothing`.

Every card in the settings is a small drawing of the real thing, so you see what you get.

- **Don't like it?** The card **The one before** brings back what you had. It's kept on disk, so it's still there tomorrow.
- A theme change on the page **Theme** only changes colors. A look changes the rest, too.

## What stays yours

**Whatever you set yourself stays.** Your sigil, the size of your icons, your gaps: put on another look and they're still there. A look only changes what you never touched, and what it is really about. `winter` without snow
wouldn't be winter.

- Sizes are always yours. No look makes your icons or your menus bigger or smaller.
- Habits are always yours: the clock, what's in the bar, which side the buttons are on, shortcuts, programs, keyboard, sound, rules.
- Take a look off with **The one before**, and everything is as you had it.

Want to be stricter? **What a look may change** has a switch for each kind of thing:

```
look_wallpaper = off
look_windows = off
```

Now no look ever touches your picture or your frames. Your sigil is off limits from the start; `look_sigil = on` lets looks bring their own. The others are `look_colors`, `look_snow`, `look_desktop`, `look_animations`, `look_bar` and `look_menus`.

## Your own

Make your desktop pretty, then type a name on the page **Looks** and save. It gets a card of its own. Put it on again a month later, and it looks the way it did when you saved it.

Or from a terminal or a shortcut:

```sh
runewm msg do look save "rainy sunday"
runewm msg do look "rainy sunday"
runewm msg do look next
runewm msg do look back
```

```
bind = super+f10 = look next
bind = super+shift+f10 = look back
```

## Give one to a friend

A look is a small text file in `~/.config/runewm/looks`. Send it. Your friend puts it into the same folder, and it shows up on the page.

```
# ~/.config/runewm/looks/lazy sunday
theme = nord
wallpaper = ocean
snow_letters = ° · .
snow_speed = 0.4
frame = retro
bar_style = island
```

It's the same language as the config file. Whatever isn't in it stays the way your friend has it. With a line `rest = usual`, everything else goes back to normal while the look is on. The ones you save have that line, so they look the same everywhere.

**Can a look from a stranger do something bad?** No. A look can't start programs, change shortcuts or read your files. If there's a line in it that isn't about
looks, RuneWM refuses the whole file and says which line it was.

Want to know how the famous ones are made, line by line? [Rices](Rices.md) explains eight of them, and the [Ricing Guide](Ricing-Guide.md) starts from zero.
