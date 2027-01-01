# Qvooth

A slightly improved version of [Smooth](https://github.com/fursonek/smooth), a shell for Windows 11 that replaces
the taskbar with a floating bar of glass islands. It is based on Smooth 0.4.1 and written entirely in Rust.

Battery levels of wireless devices are read by code from
[BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) 3.0, built into the same program.

![Islands: reorder icons and fold an island](docs/ru/islands.gif)

| Quick settings | Settings | Home panel |
|---|---|---|
| ![Quick settings](docs/ru/quick.png) | ![Settings](docs/ru/settings.png) | ![Home panel](docs/ru/home.png) |

## What is different from the original

**Language**
- Russian interface, including dates, plural forms and units. It is picked automatically on a Russian Windows.

**Device batteries**
- A new island shows the battery of your wireless mouse, headset, keyboard or controller.
- Click it for a list with a level bar for each device.

**Your own islands (up to four)**
- Move apps from the bar to a separate island through the right-click menu.
- Drag icons from "In the background" (the tray) straight onto your island.
- Reorder icons by dragging them, move them between islands, or drag them off to remove them.
- Fold an island into a single button and unfold it again.
- Give each island a name and a sign of its own.
- Drop shortcuts and programs from the desktop onto an island.
- With several screens, choose which screen each island is on.
- Unread messages show as a red number on the app's icon (Telegram, Discord and others).
- The "Night light" button switches it right away instead of opening Windows settings.
- Reorder the background icons in quick settings by dragging them.

**Battery and background icons**
- A notice when a mouse or headset runs low (10, 20 or 30 %).
- Background icons stay after Qvooth is restarted or updated.
- Qvooth starts at sign-in before most programs, so their icons reach it.

**The bar**
- A "Minimize all windows" button in the corner of the screen, like in Windows.
- Change the order of islands with arrow buttons in the settings.
- Hide the pill if you do not need it.

**Window animations**
- Minimize, restore, close and Alt+Tab effects, off until switched on in Settings → Animations: four styles for minimizing, four for closing, three speeds.
- Nothing is injected into other programs, so games and anti-cheat are not touched. Games over the whole screen are not animated.
- The idea and the effects follow the Windhawk mod "Windows Animations" by ReDrag (MIT); the code is new.

**Mouse cursors**
- Settings → Cursors: ten sets by [ful1e5](https://github.com/ful1e5) (GPL-3.0), fetched from their releases when first chosen and checked by their SHA-256. One click brings your own cursor back. Or bring a set of your own, from a folder or an archive.

**Downloads**
- A download manager inside, built on the engine of [Prism](https://github.com/FortoGraphy/prism-download-manager), used unchanged: several connections per file, pause and resume.
- The list opens from the arrow button in quick settings: paste a link, pause, resume, open the folder.
- The Prism browser extension hands its downloads to Qvooth, magnet links and torrent files too.
- A click on a finished download opens the file; a button beside it shows it in its folder.
- Settings have a page of their own for it: start without asking, the folder, how many at once, connections, a speed limit.
- A video page (YouTube and others): paste the link and pick the quality or just the sound. The first time, the engine fetches yt-dlp and ffmpeg.
- Several links at once, a pattern like `file[01-20].zip`, or all links of a page sent by the browser extension.
- "Later" puts a download into a queue, which can start and stop by itself at a set hour.
- If Prism itself is installed, it keeps doing the downloading.

**Setup**
- One single `exe`: name it `Qvooth-Setup-<version>.exe` and a double click installs it. No administrator rights needed.
- A bar that stops answering, or whose window something has hidden, puts itself right.
- Updates come from this repository: the app looks for a new release, installs it with one click and keeps your settings and islands.
- A pushed tag `vX.Y.Z` builds and publishes the release by GitHub Actions.

## Install

Download `Qvooth-Setup-<version>.exe` from [Releases](https://github.com/qviqliq/qvooth/releases) and run it.
To remove it, use *Installed apps* in Windows settings. The file is not signed, so SmartScreen may warn you.

## Build

You need Rust (`stable-x86_64-pc-windows-msvc`) and the Visual Studio Build Tools.

```powershell
cargo build --release
```

The result is `target\release\qvooth.exe`. Rename it to `Qvooth-Setup-<version>.exe` to use it as an installer.

## Credits and license

Almost all of the code was written by the authors of [Smooth](https://github.com/fursonek/smooth) and
[BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor), which is itself a rewrite of the
original BatteryHub by krisgfx9. The changes listed above were made in December 2026 with the help of
Claude (Anthropic).

The download engine is [Prism](https://github.com/FortoGraphy/prism-download-manager) by Jan Sechovec and
contributors, MIT license. It includes the UnRAR library by RARLAB under
[its own license](https://www.rarlab.com/license.htm), used to extract archives only.

Licensed under GPL-3.0: see [LICENSE](LICENSE), [batteryhub/LICENSE](batteryhub/LICENSE) and
[third-party notices](batteryhub/THIRD-PARTY-NOTICES.md). The descriptions of the original projects are in
[README.upstream.md](README.upstream.md) and [batteryhub/README.md](batteryhub/README.md).
