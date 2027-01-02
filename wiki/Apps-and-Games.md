[RuneWM](../README.md) › [Wiki](README.md) › **Apps and Games**

# Apps and Games

Normal apps just work. This page is for the ones that need a word.

## X11 apps

They run through Xwayland, which starts by itself when the first one needs it. If Xwayland crashes, RuneWM starts a new one. The X11 apps are gone then, but the rest of your desktop isn't.

With a `scale` other than 1, X11 apps look soft. That's the same everywhere, X11 doesn't know better.

## Games

- `Super+F` makes any game full screen, even if it doesn't want to.
- In full screen the bar, the snow and all animations stop, and the game gets the graphics card for itself.
- The mouse stays locked in games that need it, and moves without acceleration for those that ask for the raw movement.
- Games that ask for explicit sync get it. That matters for NVIDIA: without it, frames flicker or come in the wrong order.

**Wine and Proton** work through Xwayland.

Many games open small windows of their own: news, a shop page, a question before you quit. RuneWM leaves those alone. They get no title, no frame and no buttons, they stay on top of their game, and you see the game through them if they are see-through. What lies behind is a little out of focus. If you want it sharp:

```
popup_blur = off
```

In the settings it's **Blur behind game pop-ups**.

To be honest: small games and Wine programs are tested, the big ones aren't yet. If yours doesn't like RuneWM, [write an issue](https://github.com/xuefeng1331/RuneWM/issues) and add the log.

Things that help with games, all in one shortcut:

```
bind = super+f10 = set animations toggle then set snow toggle then set quiet toggle
```

## Electron apps (Discord, VS Code, Obsidian)

They pick Wayland by themselves in newer versions. If text looks soft, help them:

```
env = ELECTRON_OZONE_PLATFORM_HINT=auto
```

## Java apps with an empty window

```
env = _JAVA_AWT_WM_NONREPARENTING=1
```

## Flatpak

Works, and Flatpak apps stay in their box. RuneWM knows which windows come out of a sandbox, and such an app can't

- take pictures of the screen behind your back. It has to ask, like OBS does.
- read what you copy while you're in another window
- type for you, or press your shortcuts
- lock the screen, or lie on top of everything

Everything else is as before: windows, copy and paste, file dialogs, games. An app that isn't from Flatpak isn't in a box, and may do all of this.

Apps that use the old X11 share one box. They can see each other's windows and what you type in them. That's how X11 was made, and RuneWM can't change it.

Sometimes that's the job. An input method has to type, so Fcitx from Flatpak is allowed to. For others there is a list, in the settings with Runesmith turned on under **Programs**, or in the file:

```
trusted_apps = org.fcitx.Fcitx5, org.example.Screenshots
```

It counts for apps that start after that. `flatpak list` shows the names.

When RuneWM runs next to another desktop, file dialogs of Flatpak apps stay with the other one. If you logged in to RuneWM, there is nothing to think about.

## Passwords

Some things need the password of an administrator: installing software, changing the clock, mounting a drive. RuneWM asks for it itself, in a window that
looks like the lock screen. It says what is wanted and who wants it. **Allow** or Enter says yes, **Cancel** or Escape says no.

![A window that asks for the password before software is installed](images/password.webp)

- Nothing else gets a key while it is open, not even a game. The desktop behind it gets darker.
- Can more than one account say yes? The arrows beside the name choose between them.
- Two programs ask at once? They wait in line.
- A wrong password counts, like everywhere on Linux. After three of them most systems lock the account for ten minutes. Closing the window doesn't count.
- Do you use a fingerprint reader or a security key for this? RuneWM notices and asks for it right away.

RuneWM never keeps the password. It goes straight to `polkit`, which is what Linux uses for this, and all RuneWM hears back is yes or no.

The settings are on the page **Lock screen**, below **When a program needs your password**:

```
ask_place = top
ask_sign = ᚦ
ask_dim = 60
```

Would you rather have the window of KDE or GNOME? Write `ask = other`. RuneWM then starts the first one it finds, for example from `polkit-kde-agent`.

## Dark mode, icons, fonts of apps

RuneWM draws its own things. How GTK and Qt apps look is their business: `nwg-look` for GTK, `qt6ct` for Qt. If `qt6ct` is installed, Qt apps are told to use it.
