# Smooth RU

**A slightly improved version of [fursonek/smooth](https://github.com/fursonek/smooth): Russian UI, wireless device battery levels, custom draggable islands, a minimize-all button and a single-exe installer. Written in Rust.**

A slightly improved version of [Smooth](https://github.com/fursonek/smooth), a shell for Windows 11 that replaces
the taskbar with a floating bar of glass islands. It is based on Smooth 0.4.1 and written entirely in Rust.

Battery levels of wireless devices are read by code from
[BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) 3.0, built into the same program.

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

**The bar**
- A "Minimize all windows" button in the corner of the screen, like in Windows.
- Change the order of islands with arrow buttons in the settings.
- Hide the pill if you do not need it.

**Setup**
- One single `exe`: name it `Smooth-Setup.exe` and a double click installs it. No administrator rights needed.
- Checking for updates is off by default, so that an update of the original does not replace this version.

## Install

Download `Smooth-Setup.exe` from [Releases](https://github.com/qviqliq/smooth-ru/releases) and run it.
To remove it, use *Installed apps* in Windows settings. The file is not signed, so SmartScreen may warn you.

## Build

You need Rust (`stable-x86_64-pc-windows-msvc`) and the Visual Studio Build Tools.

```powershell
cargo build --release
```

The result is `target\release\smooth.exe`. Rename it to `Smooth-Setup.exe` to use it as an installer.

## Credits and license

Almost all of the code was written by the authors of [Smooth](https://github.com/fursonek/smooth) and
[BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor), which is itself a rewrite of the
original BatteryHub by krisgfx9. The changes listed above were made in December 2026 with the help of
Claude (Anthropic).

Licensed under GPL-3.0: see [LICENSE](LICENSE), [batteryhub/LICENSE](batteryhub/LICENSE) and
[third-party notices](batteryhub/THIRD-PARTY-NOTICES.md). The descriptions of the original projects are in
[README.upstream.md](README.upstream.md) and [batteryhub/README.md](batteryhub/README.md).
