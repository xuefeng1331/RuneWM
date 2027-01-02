# What changed

The newest version is on top. I only started counting when 1.0.0 was ready, so the older numbers were given afterwards.
The commits and the dates are the real ones. Yes, most of this happened in very few nights.

## 1.7.0 (2027-01-02)

The end of a round about things that go wrong, and about speed. Nothing new to click here, but two old bugs are gone.

- When a GTK 4 app crashed or got killed, RuneWM could keep the last picture of its windows until you logged out. That only hit apps that draw without the graphics card, and windows you close yourself were always fine. Now nothing stays behind, and a test ends every kind of window the hard way to make sure.
- If you pulled something out of a slow app and let go too early, the app never heard that the drag was over and could wait forever. Now it gets its answer.
- New tests measure how long a frame takes with 1, 50 and 100 windows, what happens while nobody does anything, and the memory. If something gets clearly slower, I'll know before you do.
- The hidden sessions are tested on GitHub now, too, on every change.

## 1.6.4 (2027-01-02)

I put a stopwatch on everything you can open.

- The overview opens without a stumble. Its first frame took 13 to 20 ms, now it's 5.
- The settings need 4 ms for a frame instead of 7. Menus, titles and the bar are painted faster, too.
- Letters that were drawn once are kept for the next time, but no longer forever. Big clocks in many sizes could pile up.
- In a virtual PC, the screen could stay dark if Xwayland started while another console was in front. Now it waits until you're back. It's only about cards without a render node, so hardly any real ones.

## 1.6.3 (2027-01-02)

For laptops. I don't have one, so a virtual PC got a made-up battery, lid and touchpad.

- Two fingers on a touchpad scroll RuneWM's own things, too: the settings, menus, the bar, titles and the zoom. Until now they only scrolled apps.
- Closing the lid turns the laptop's own screen off if it doesn't sleep. With another monitor plugged in, RuneWM moves over there.
- The brightness keys change the monitor you're looking at. After plugging in another one, they still changed the first.
- The warning about an empty battery leaves when you plug it in.
- A monitor that you plug in while the screen is off lights up right away.

## 1.6.2 (2027-01-02)

The graphics card can have a bad day.

- If the card is reset, RuneWM builds everything again and goes on, windows included. I could only test that by asking for it, as no card here wanted to crash.
- After sleep, everything is drawn from scratch. With a card that forgets its pictures, the screen stayed black.
- If a frame never gets to the monitor, RuneWM tries again after two seconds instead of waiting forever.
- `Super+Ctrl+Shift+B` starts the graphics again by hand, for garbage on the screen.

## 1.6.1 (2027-01-02)

Windows that need you.

- If an app doesn't answer for ten seconds while you use it, its title says so. Close it, and RuneWM asks whether to wait or to force it. `hang_after` is how long it waits.
- A window that wants you, such as a chat with a new message, gets a mark in its title, in the dock and on its workspace in the bar. `Super+U` goes there. `urgent = off` turns it off.
- `workspace_colors` takes a fourth color for it, scripts get the event `urgent`, and the JSON says `urgent` and `stuck`.

## 1.6.0 (2027-01-02)

What RuneWM keeps to itself.

- The log only names the programs that were started. What they were started with stays out of it, as that can be a password or an address.
- Only you can open `~/.local/state/runewm`, where the log is. Before, other accounts on the same PC could read it.
- If RuneWM crashes, the reason is in `log.old` now.
- A new wiki page, [Safety](wiki/Safety.md): what RuneWM protects you from, and what it can't.
- GitHub runs the small tests on every change now, so a broken one is seen right away.

## 1.5.3 (2027-01-02)

A crash is no way in.

- If you start RuneWM by hand from a text console and it crashes while the screen is locked, that console is logged out now. Before, your shell was there for everybody.
- The same goes for `runewm msg quit` while it's locked.

## 1.5.2 (2027-01-02)

Apps in a box stay in their box.

- Flatpak apps can't take pictures of the screen, read what you copy elsewhere, type for you, lock the screen or lie on top of everything anymore. They can still ask, as OBS does.
- `trusted_apps` is the list of Flatpaks that may do it anyway. Fcitx is on it, because somebody has to type your Vietnamese.
- `runewm msg key` and its friends are for my tests. In a real session they say no now.
- Fixed: on systems that allow few open files, too many apps at once could end RuneWM. Now only the ones that don't fit are sent away.

## 1.5.1 (2027-01-02)

Stop means stop.

- An app you stopped has to ask again before it sees your screen. Until now it could simply start again.
- If a shared window is gone, the app has to ask. It used to get another window of the same app.
- **Remember this** is a switch in the question now, and it's off until you turn it on. Everybody has to ask once more after this update.
- **Don't share** is the first line of the question. If you were typing when it came, Enter means no. It used to mean your whole screen.

## 1.5.0 (2027-01-02)

Games with many small windows, such as Wuthering Waves, look the way their makers meant it.

- Pop-ups of Windows games have no title, no frame and no buttons anymore. They lie on top of their game, and you see the game through them.
- What lies behind a see-through pop-up is out of focus. `popup_blur = off` keeps it sharp.
- A game stays in full screen when one of its pop-ups opens. The pop-up doesn't become a full screen of its own.
- Small notices of a game don't take the keyboard away from it.
- The three title buttons are for free windows only. Tiles have none: close them with `Super+Q`, or with a right click on the title.
- Fixed: RuneWM told X11 apps the order of the windows upside down. Some clicks went to the window below.
- Fixed: see-through X11 windows were black where you should see through them.
- Fixed: the clock in the bar could be one second late.

## 1.4.0 (2027-01-01)

Mostly the settings. They got shorter words and better manners.

- The settings are a window now. Drag them, leave them open while you work, go to another workspace and come back.
- Your input method works in RuneWM's own fields: Telex, pinyin, and whatever else Fcitx knows. Only passwords stay private.
- RuneWM doesn't look for pictures on your PC anymore. The page **Wallpaper** starts empty, and you add pictures or folders yourself.
- Pictures are chosen in a window with folders and small pictures. Your profile picture, too.
- Web pages have short titles: `xuefeng1331/RuneWM GitHub - Chromium` and not the whole story. `title_short = off` brings the story back.
- The same thing has the same name on every page, in fewer words. What is RuneWM's own style says `ᚱᚢᚾᛖᛋ`. Your file stays as it is, only the words in the window are new.
- Fixed: the order of the bar snapped back after you typed in it, if the settings had moved a part before.
- Long values, such as the order of the bar, get the room they need.

## 1.3.2 (2027-01-01)

More room in the bar.

- Small parts side by side share a box, such as the bell, the switches and the settings. **Small parts share a box** on the page **Bar** turns it off.
- The clock stays in the middle, with free room on both sides. Long titles and songs end before they get there.
- A song isn't named twice. If the title of the window says it already, as with films in a browser, the bar shows only its icon.
- The wheel goes through the workspaces where the workspaces are. Before, the whole bar did that, and every touch of the wheel took you somewhere. `bar_wheel = workspaces` brings it back.
- The sigil is as far from the lower edge as from the right one, and no line of the wallpaper runs through it anymore.

## 1.3.1 (2027-01-01)

Found by living in it for one morning.

- Fields are real fields now. Click between two letters and type there, mark with the mouse or `Shift`, copy, cut and paste, also from and to your apps. In the settings, the app menu and all the other menus.
- The order of the bar is for everybody. You don't have to be a Runesmith to move the clock.
- The dock comes and goes with an effect, also when you turn it on or off. It does what your menus do, or something of its own: **It appears** and **It disappears** on the page **Dock**.
- Screenshots work while the settings or a menu are open. So do the keys for the volume, the music and the brightness.
- Fixed: the dock kept its old look after you changed it in the settings. You picked pictures and got letters.
- Fixed: the input method in the bar only changed when you let go of `Ctrl`. Now it changes when the input method does.
- Fixed: desktop icons looked through the letters while one workspace turned into another. The letters bring them and take them now.
- Fixed: a letter could come twice when the PC was busy for a moment.
- Fixed: the lock screen and the password window vanished at once. Their effect for leaving was there all the time, and nobody ever saw it.

## 1.3.0 (2027-01-01)

The first one after somebody moved in for real. You notice a few things then.

- Pockets for everyone: `Super` and the key above `Tab` takes out a terminal, and puts it back. Where it comes out, how big it is, and whether a click beside it sends it away: page **Windows** of the settings.
- Sounds, if you want some: for notifications, warnings, screenshots, the volume and logging in. Yours or those of your system. All of them are off until you pick one.
- Apps that ask to start at login do. RuneWM never looked for them before. Nothing starts twice.
- One button for the input method, not two, and it says what you want it to say.
- Lines that you clear from a list leave one after the other, and there are three ways to go.
- The search in the settings finds groups and lists, too, and the words can be in any order.
- `Esc` closes the settings right away, wherever you are in them.
- The settings can open with the page you were on.
- What you can only pick from looks like a list now. Only what you can really type in looks like a field.
- Fixed: a new window could lie on top of the other tiles. Apps such as kitty remember that they were as big as possible, and RuneWM believed them.
- Fixed: about every second click on a page of the settings showed an empty page until the mouse moved.
- Fixed: the input method was a white square in the bar, and wasn't there at all until you had typed something.
- Fixed: a window that came to lie under a resting mouse didn't notice it.
- Fixed: four apps had icons of something else. PowerShell was a shower.
- Fixed: empty space in menus, cards and the dock was bigger on one side than on the other.
- Fixed: a right click on many parts of the bar did nothing. It opens the settings of the bar now.
- The look **matrix** is called **phosphor** now, and nothing rains in it anymore. Your settings don't have to change.

## 1.2.0 (2027-01-01)

For the desktop you look at when no window is open.

- A dock, on any side of the screen, with icons that are typed in letters. Drag things into it, around in it and out of it. It's off until you turn it on, on the page **Dock** of the settings.
- Four new widgets: a to-do list you tick off with a click, a timer with breaks, the weather in letters, and the shortcuts you want to learn.
- Fixed: at every lock you saw a letter for a blink, and only then your picture.
- Fixed: right after you picked something from a list on the login screen, the button under that list missed one click.
- Fixed: saving the settings changed who may read the file. A private one stays private now.

## 1.1.0 (2027-01-01)

The one that goes on before you're logged in, and that installs itself.

- One line installs it, on Arch and its family: `curl -fsSL https://raw.githubusercontent.com/xuefeng1331/RuneWM/main/install.sh | bash`. It asks, shows the plan, and changes nothing before you agree.
- Every release comes with a finished package now. Nobody has to wait for a compiler anymore.
- RuneWM brings its own runes. Before, they were empty boxes if you didn't have the right font.
- A lock screen of our own. `Super+L`, a big clock, and a password made of random runes. It comes and goes with the same magic as your windows, and it has a page of its own in the settings.
- It can lock before the PC sleeps, and turn the screen off sooner while it's locked.
- A login screen of our own, if you want it. Choose who you are, which desktop, and the power mode. `sudo runewm-login use` turns it on, `leave` brings back what you had.
- It uses your monitor the way your desktop does, so nothing goes black on the way in. The desktop comes in with an animation, and you choose which.
- The page **Account** in the settings: your name, a nickname, your picture, the login screen, and logging in without a password.
- **Switch user** in the power menu, if there is more than one of you.
- Tell RuneWM where your pictures are, as many folders as you like. It reads almost every kind of picture now.
- Letters or the picture as it is: the choice stands right above your pictures.
- The lock screen and the login screen can have a picture, too.
- `Ctrl+A` marks everything in a field.
- The control center. `Super+A`, or its new button in the bar: tiles to switch things on and off, sliders, your music, what you missed, and a row of buttons. You choose what is in it, and you can make tiles of your own.
- **Stay awake**: a tile and a shortcut (`awake`). Nothing locks and the screen stays on, until you turn it off.
- RuneWM asks for your password itself when a program needs more rights. The window says what is wanted and who wants it. Its place, its rune and the way it opens are yours to change.
- Closing that window doesn't count as a wrong password. With most others it does, and three of those lock your account for ten minutes.
- A start that falls into the moment when another desktop is leaving tries again now, instead of giving up.
- Fixed: the screen could freeze after changing the resolution.
- Fixed: a film behind the lock screen kept the screen on all night.

## 1.0.0 (2026-12-31)

The first one with a number that means something.

- The wiki is part of the project now, in the folder `wiki`. 34 pages, and you can read them without leaving GitHub.
- The look **neon rain** is gone, and the wallpaper with the city at night went with it. If you had `wallpaper = city`, pick another one.
- The readme says who this is for: people who like to change things until it's theirs.
- Fixed: files you dragged out of an app very quickly often didn't arrive.
- `runewm --version` says which one you have.
- The tests clean up after themselves, and they say how much memory they needed.
- The numbers for memory, processor and graphics card were measured again, and this time the graphics driver's part is in there too.

## 0.9.0 (2026-12-31)

Your settings are yours.

- Another look or theme leaves alone what you have set yourself, like the size of your icons or your sigil.
- One reset button, for a setting, a page or everything. It can be undone.
- The icons of the power menu are typed with letters. Five kinds, or your own.
- About fifty small new settings. Turn all the colors of a theme, name your workspaces, dress a single widget.
- The settings file starts with the simple ones and says which are for runesmiths.
- Fixed: going from look to look could mix up two of them.
- Fixed: undoing a reset could lose your own words, other files and comments.

## 0.8.0 (2026-12-31)

- Drag files from the desktop into apps and back. It's always a copy, so nothing gets lost.
- The search in the settings says where each hit belongs.
- Fixed: lists of networks and Bluetooth devices changed their order while open, so a click could hit the wrong line.
- Fixed: a screen that failed once stayed black until the next start.
- Fixed: a drawing or theme that isn't a real file could eat all the memory.

## 0.7.0 (2026-12-28)

- A menu on every window title, and windows that remember their place.
- A magnifier, a color picker, a trail behind the mouse, and a mouse pointer you can find by shaking it.
- Walk along the bar with only the keyboard.
- Programs that have no menu entry can be started, too.
- Saves power on battery if you want it to.
- Fixed: films stuttered under the magnifier, long pasted texts were cut off, fine mouse wheels went too far.

## 0.6.0 (2026-12-28)

- Whole looks: put one on, save your own, give it to a friend. And a theme for the night.
- Pick a wallpaper by its picture.
- Super+V shows what you copied before.
- A small display when you change the volume or the brightness.

## 0.5.0 (2026-12-28)

- All workspaces at once with Super+O.
- Swipes on a touchpad, and more settings for mice.
- Menus as a grid or as tiles. The app menu can do sums.

## 0.4.0 (2026-12-28)

- Change each part of the bar on its own. Small tips say what a part does.
- Notifications with pictures, a countdown and quiet hours.
- Six layouts for tiles, one of them with tabs.

## 0.3.0 (2026-12-28)

- Animations can come from any side, the middle, the corners or your mouse.
- More wallpapers, snow that stays on your windows, and your sigil anywhere on the screen.
- More looks for desktop icons, new widgets, and other faces for the clock.

## 0.2.0 (2026-12-28)

- The bar goes on any side. It has tray icons, sound, network, Bluetooth, music, notifications and a calendar.
- Files, folders and widgets on the wallpaper.
- The corners of the screen can do something, and wallpapers can take turns.

## 0.1.0 (2026-12-28)

The first one that isn't a beta.

- Logins stay when you switch between desktops. No more typing codes from your phone again and again.
- Tiles like in Hyprland, or free windows like in Windows. You choose.
- A menu says who can see your screen. Before, one wrong click stopped the recording.
- Drop a window on a workspace in the bar, and it flies there.
- No more glass. This is a desktop made of text.

## 0.9 beta (2026-12-27)

- Pictures in the readme.
- Fixed: something left over from RuneWM could keep the graphics card from the next desktop.
- A fixed mistake in the settings file takes its message away.

## 0.8 beta (2026-12-27)

- Every setting has a line that says what it does. The deep end hides behind a switch called Runesmith.
- Works with more hardware and needs less memory.
- Broken apps can't freeze, crash or outgrow the desktop anymore.

## 0.7 beta (2026-12-27)

- The logo, the license and a readme for everybody.
- Shadows, your own shaders, a look for a single window, key modes and pockets.
- The settings file can include other files and use words of your own.
- Fixed: quitting could disturb the desktop that took over.

## 0.6 beta (2026-12-27)

- Resolution, scale, rotation and night light. If you can't see the new picture, it goes back by itself.
- Windows snap to edges and corners while you drag them.
- A real settings window with pages, your own frames, themes, parts of the bar and rules for windows.
- Fixed: some X11 windows could open and close forever.

## 0.5 beta (2026-12-27)

- Screen sharing for OBS and calls.
- Dialogs and warnings stay above their window.

## 0.4 beta (2026-12-27)

- It's called RuneWM now. Before this it was glyphwm.
- A new look, animations and themes. Settings show at once.
- Fixed: the word list for Chinese and Japanese covered what you were typing.

## 0.3 beta (2026-12-27)

- Runs on the real screen, not only in a window.
- Fixed: an app that hangs was thrown out.

## 0.2 beta (2026-12-27)

- Notifications, screenshots, typing in other languages, and Super+L locks the screen with hyprlock or something like it.
- X11 apps, games that hold the mouse, and it knows when you're away.
- Fixed: Wine games didn't get the keyboard until you clicked them.

## 0.1 beta (2026-12-27)

- The first one that opens a window. Tiles, frames made of text, the keyboard and the mouse.
- A bar, an app menu, a window switcher, a power menu, and a wallpaper made of letters.
