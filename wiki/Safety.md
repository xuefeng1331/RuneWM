[RuneWM](../README.md) › [Wiki](README.md) › **Safety**

# Safety

What RuneWM protects you from, and what it can't. No big words, just the list.

## In short

| | |
| --- | --- |
| Somebody walks up to your locked PC | protected |
| A Flatpak app that is too curious | protected |
| An app that wants to see your screen | it has to ask, and **Stop** means stop |
| A normal program you started yourself | **not** protected. It may do whatever you may do |
| Somebody with a screwdriver, or a USB stick to start from | **not** protected. That's what an encrypted disk is for |

## While it's locked

- Nothing of your desktop is drawn. Not one picture of it goes to the monitor, to a recording or to a call.
- Keys and clicks only reach the lock. Volume, music and the way to another text console still work.
- PAM checks the password, in a little program of its own. If that one crashes, the screen stays locked.
- If RuneWM itself crashes, nobody gets in. You're back at the login screen. If you started RuneWM by hand from a text console, a second little program logs that console out, so nobody finds your shell open.

If your PC logs you in by itself, a lock can't do much: whoever turns it off and on again is in.

Another exception is `tmux` or `screen` on a text console. If you start RuneWM from inside one of them, the crash only closes that one window of it. Start it without, or use a login screen.

## Apps in a sandbox

Flatpak tells RuneWM which windows belong to a sandboxed app. Those apps can't take pictures of the screen, read what you copy elsewhere, type for you, lock the screen or lie on top of everything.
What they can do instead is ask. More about it, and about exceptions, in [Apps and Games](Apps-and-Games.md#flatpak).

## Normal programs

A program from your distribution, or a script you copied from the internet, runs as you. It can read your files, take pictures of your screen and tell RuneWM what to do with `runewm msg`.
Every desktop on Linux works like this. A window manager can't change it, so be picky about what you start.

- `runewm msg` only listens to your own account. Other people on the same PC can't use it.
- Looks that you get from others can't start programs. RuneWM leaves those lines out. A whole `config` file from a stranger can, so read it first.
- Apps that use the old X11 can see each other's windows and keys.

## Sharing your screen

RuneWM asks every time, unless you turned on **Remember this**. The red sign in the bar is there as long as somebody is watching. See [Recording and Sharing](Recording-and-Sharing.md).

## What RuneWM writes down

All of it is in `~/.local/state/runewm`, in a folder that only you can open. Nothing is sent anywhere.

| File | What's in it |
| --- | --- |
| `log`, `log.old` | what happened since the last start, and the time before: names of programs, but not what you told them |
| `apps` | how often you opened which app, to sort them |
| `places` | where windows were |
| `shares` | who may see what again, if you said **Remember this** |
| `before-reset` | your settings from before the last reset, so you can have them back |
| `icons`, `face.png` | where your desktop icons lie, and a small copy of your profile picture |

Texts that you copied are only kept if you turn on `clips`, only in memory, and never if an app says they're a secret, as password managers do.

The weather widget asks a weather service on the internet for the place you gave it. Without the widget, RuneWM doesn't go online at all.

## You found a hole

Please don't write down how it works where everybody can read it. [Open an issue](https://github.com/xuefeng1331/RuneWM/issues) that only says you found one, and we'll find a quiet place for the rest. I'll fix it first and thank you in public after that.
