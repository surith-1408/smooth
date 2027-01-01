# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 1.3.0

This version brings together everything that is new in the original Smooth 0.7.0 and 0.7.1 and all that was here before. Most of what
is new is off until you switch it on, and the settings have a search field to find it.

### New, from the original Smooth

- The bar can stand upright at the left or the right edge, has a left and a right end next to its middle, and can be one strip of glass.
- Smooth speaks 40 languages. Arabic and Persian are laid out from right to left.
- The battery in percent, the batteries of Bluetooth devices, an island for the graphics card, and a compact form of everything that is
  measured.
- The pill can show the words of the song, a finished download, Caps Lock and a reminder before an event.
- Start has folders, a list with letters, three sizes and three places to open. Win+X opens the tools of Windows.
- Apps on the bar show badges and the progress of a copy, take files dropped on them, and can have an icon for every window.
- Virtual desktops on the bar, touch everywhere, and more ways to use Alt+Tab.
- Text from a picture, QR codes for links, and a clipboard list that is encrypted on the disk.
- A calendar panel, a second calendar such as the lunar one, a stopwatch, and the weather hour by hour.
- Settings can go into a file for another PC, there is a version for ARM, and Smooth calms down while Windows saves energy.
- The taskbar of Windows should no longer flash on a second screen, and maximized windows follow when the bar moves.
- It is still one file of 4 MB, and does next to nothing while nothing happens.

The [list of changes of the original](https://github.com/fursonek/smooth/blob/main/CHANGELOG.md) has all of it.

### Kept from here

- Waves, bars and the halo that move to music, cards while pointing at an island, Deadlines, dividing the screen by dragging a window from the
  bar or from Alt+Tab, two rings for the AI limits, swiping between players, and pairing Bluetooth devices.

## 1.2.1

- The AI limits are two rings, one inside the other: the outer one is your week, the inner one the session. More than one account
  stand next to each other. Point at them to read the numbers.
- The limits of the Claude app are right again when Windows keeps its files in a place of their own. Smooth read an old copy instead.
  This fix by vijay141516 was proposed for the original.
- The space behind the bar no longer takes the colour of a strip that floats at the edge of a window, like the green one of Spotify
  while it plays on another device.
- Headphones and speakers can be connected and disconnected with a click in the Bluetooth list. It also shows new devices nearby, and a
  click pairs one of them. Those that do not let go when asked are disconnected at the radio. Connecting comes from the original Smooth, and pairing from a proposal by pabloescobar-reborn.
- The waves move slowly while the music plays on another device, such as your phone. Settings → Appearance → "Move without sound" switches it off.
- The power mode can be chosen again on newer versions of Windows, which remember one for the battery and one for the mains. Plans that have
  no modes show none. Both come from the original Smooth.
- Rings whose numbers are more than five hours old are faded.

## 1.2.0

Everything that is new in the original Smooth 0.6.0, and fixes for what people reported there.

### New

- Smooth speaks 16 languages: English, Czech, German, Spanish, French, Italian, Hungarian, Polish, Portuguese, Vietnamese, Turkish,
  Russian, Japanese, Korean, and Chinese in both ways of writing. It follows the language of Windows, or the one you choose under
  Settings → General.
- "Dentist tomorrow 3pm" works in all of them, and so does a timer. Smooth also understands the languages of the keyboards you have
  installed.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands. It can be dragged along the bar like the others.
- Win and Alt+Tab can open Smooth in full-screen games too. They follow what you chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code. Choose it under Settings → AI limits.
- Alt+Tab shows a picture of minimized windows.
- Your own events count down in the pill, not only those from calendar links.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a checksum and a proof that it was built from the public code.
- The keys for the brightness show it in the pill, like those for the volume.

### Better

- While the screen is off or locked, Smooth looks for changes only twice a minute, and a program that counts in its title no longer
  keeps it busy.
- Files are written in the background, so a slow disk no longer holds up the bar.
- The islands can be dragged along the bar while the settings for them are open.

- The settings stay open next to other windows, so you can look something up while you change them.
- Login codes from notifications are not written to the disk, unless you keep one. Those that older versions kept there are removed.
- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them, and knows more kinds of web addresses.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.
- Removing Smooth leaves nothing behind that it added elsewhere.
- The language no longer depends on your region. With Windows in English, Smooth is in English.

### Fixed

- The Start menu of Windows should no longer open together with ours. That happened with games like Counter-Strike 2, on a busy PC, and
  next to PowerToys. If it still does for you, tell us in which game.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when Smooth starts before it. A restart of Explorer is no longer held up, and icons in the background
  come back after it.
- With space reserved for the bar, windows end where it begins again.
- The bar stays while the menu of an icon in the background is open. Their menus open next to them, and a double click reaches them.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- A window closed in Alt+Tab no longer leaves a gap, and a last row that is not full stands in the middle.
- "Draw on it" opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.
- Cleared notifications stay cleared.
- The pill names only programs that really use the microphone.
- The limits of Codex come from the newest session of the account you use.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- Login codes that look like a year are found, and telephone numbers are not taken for one.
- The calculator reads 5,000 as five thousand, and a price is no longer taken for a time.
- A copy of more than 500 files is kept whole.
- "Run as administrator" keeps what a shortcut hands to its program.
- Steam games are in Start once, not twice.
- A calendar that only half arrived no longer replaces the whole one, so its events and deadlines stay. Very long calendars are read to
  their end.
- A calendar with very many events keeps the next days, not some far away.
- The space reserved for the bar comes back when Windows forgets it, so maximised windows no longer slide under the bar.
- A panel or the bar no longer stays empty after the graphics card was busy for a moment.
- Clearing all notifications clears them in Windows too.
- Clicks reach icons in the background that did not answer before.
- Smooth joins Wi-Fi networks whose names have letters outside English.
- The menu of a right click stays where you clicked when another panel closes.
- The network speed no longer jumps up for a moment when the connection comes back.

These last fixes were proposed for the original and are here already. Thank you njarrar, eylyilmaz, electr0, spartaque12, kutsaltotem,
sweatshopking, Mihai Constantinescu and Yash Rawalkar!

More than fifty people made this version. For the languages, thank you AlexBrin, ltwpzhg3794-cmyk, NikolaJyun, giorno3247, nazunamoe,
networkchannel, pavelsiller, ardakrt, aquirozdev, DeadforKen, miguepaintball, VitorAf0nso, luh3o, recn1, 23xjzjdfqif123175,
Carpethuret and Taekominami! For everything else, thank you 4i8, 9050nasser, AakashMutum, adityasinha-4real, akashsaladi,
benoitzelsmann, BlackSoul1337, CJKaufman, cremedebacuri, Danielxpj, daviddimi, demacrook, DizaDesire, dxrk666, fransobral,
GOLDSTEALTH, Hasher95, Incognito391, Istiak-ahamed, lemon079, lunar-me, mirpri, MMETehrani, Normolo, p4c1f1cu5, pyrosensei,
RevKM, rudycelekli, saltlake002, ssh-gaurav, uqruu8, vijaydotin, vladimirdeynichenko, VoolFI71, webtools-dotcom, X1nDi, Xiasts,
yrCodem, yuvrajsarvaiya505-lgtm, damian5602, melkor2193 and brnmadalena, and everyone who wrote down what went wrong!

## 1.1.1

### New

- Scrolling over the bar can change the volume the other way round. Turn on "Reverse volume scrolling" under Settings → Bar if two
  fingers up on your touchpad make it quieter.

### Fixed

- The power menu has what you chose in the control panel of Windows under "Choose what the power buttons do": Lock, Sleep and Hibernate
  come and go with it.
- "Shut down" shuts down completely when fast startup is turned off in Windows.

## 1.1.0

Deadlines, a calmer calendar, and everything that is new in the original Smooth 0.5.0.

### New

- Deadlines have an island of their own: what is due next and how long is left, yellow within three days and red within one. Click it for
  the whole list, tick things off, or add one: "report 15 Jan 17:00". Turn it on under Settings → Bar.
- Assignments from Canvas come in by themselves once its calendar is added. Every calendar has the switch "Use for deadlines"; it starts on
  for Canvas and off for the rest.
- A deadline can be in the to-do list too, and a to-do can be a deadline. Ticked off in one, it is ticked off in the other.
- Click an event in the calendar to make it a deadline or a to-do. If the event moves, the deadline moves with it.
- Dates such as "15 Jan" and "15/01" are understood wherever you add something.
- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 28 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent of Windows also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- A day with many events no longer covers the line where you add one. The calendar and the events scroll as one: the panel first grows as
  far as the screen allows, then the calendar makes way for the events. The list above only scrolls with the pointer on it.
- Start opens above the middle of the apps, no longer off to one side above its button.
- Swiping over the music no longer ends at a browser tab that plays nothing, with no way back.
- The calendar stays where it is while you go from day to day and month to month.
- An event that is in two of your calendars shows once, if everything about it is the same. The room is no longer cut off by a long
  title.
- Titles from Canvas come without the number of the course.
- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you yanexx01, W4L0KI, marotherwise, ardakrt, till-tus,
AetherLapse, usopp-sama, VitorAf0nso, desmonub, juminai, MihCWats, samu-el, Kukzze, yrCodem, uqruu8, arex6240,
Jnyananjan, dlndaii, n3vzery, electr0x0 and everyone who wrote down what went wrong!

## 1.0.0

The first version of this fork. It has all of Smooth 0.4.1, what was added to the original up to 25 December 2026, and this:

### Fixed

- Alt+Tab pressed twice in quick succession no longer ends up at the third window the next time.
- Alt+Tab starts with the window used last, also when another one stays on top.
- The pointer no longer chooses a window in the switcher just by being there. A click still does.
- The settings stay where they are scrolled to when something is changed.

### New

- The bar moves to your music: waves, bars, or both, with a halo around the islands if you like. Each beat plucks the waves like
  strings, or makes them swell if you prefer that. The colours are a mix of the album cover, the windows that are open and the
  wallpaper, and all of it shows dimly through the islands. It fades out when the music stops. *Settings → Appearance → While music
  plays* has the choices, a slider for how far it moves, and switches it off.

### Better

- A panel opens where you click: the clock opens Home above itself, and Start opens above its button.
- Rest on an island for a moment and a small card shows the most important: controls for the music, what is planned today, the next hours
  of the weather, the programs that need the most. *Settings → Bar* switches it off.
- The settings of Windows are one click away wherever those of Smooth are: in Home, in the quick settings and in the menu of the bar.
- New versions come from this fork, so an update does not take away what is different here.
- Each window in the switcher has a button that closes it, and the others stay.
- Drag a window out of the switcher, or by its picture above the bar: at the left or right edge of the screen it takes that half, in a
  corner a quarter, and at the middle of the top edge all of it. Below that edge a choice of layouts waits, such as two thirds beside one.
  Windows' own split screen does this, so it suggests a second window and both can be resized together.
- The bar is as high as the taskbar of Windows. *Settings → General → Size* makes it larger again.
- The window switcher is wide rather than square, and each picture has the shape of its window.
- The icon under the pointer stands out: those next to it hardly grow any more.
- When several apps play something, swipe sideways over the music with two fingers, or pull it aside with the mouse, to go from one to the
  next. Dots show how many there are.
- A button for shuffle next to the title of what is playing, where the player allows it.
- A click on the cover or the title of what is playing goes to the program that plays it.
- Windows seem to go on behind the bar: where one comes up to it, the strip shows it as if below frosted glass, without covering any of it.
  On the desktop there is nothing but the wallpaper. *Settings → Appearance → Behind the bar* also has a frosted wallpaper, or nothing.
- The accent can follow the one of Windows, or the cover of the music that plays: W and ♪ next to the colours.

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
