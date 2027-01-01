<div align="center">

<img src="packaging/hyprisle.svg" width="96" alt="">

# Hyprisle

**A strip of glass pills in place of your top bar. Each pill grows into whatever you need.**

For [Omarchy](https://omarchy.org) and [Hyprland](https://hypr.land), written in Rust, drawn on the graphics chip.

[![Release](https://img.shields.io/github/v/release/lucifer046/hyprisle?color=7daea3&label=release)](https://github.com/lucifer046/hyprisle/releases/latest)
[![Checks](https://img.shields.io/github/actions/workflow/status/lucifer046/hyprisle/ci.yml?branch=main&label=checks)](https://github.com/lucifer046/hyprisle/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/licence-GPL--3.0-e1875c)](LICENSE)

**[Website](https://lucifer046.github.io/hyprisle/)** · [Install](#install) · [Features](#features) · [Use](#use) · [Settings](#settings) · [Updates](#updates) · [Privacy](#privacy) · [Contribute](#contribute)

<img src="docs/images/hero.png" alt="The strip with the home panel open: player, timer, to-dos and calendar">

</div>

## Features

| | |
|---|---|
| **Springs, not slides.** Pills grow into panels, make room for each other, and can be interrupted at any moment. | **Your theme.** Colours come from your Omarchy theme and change with it. The blur is Hyprland's own. |
| **Everything your bar had.** The same icons in the same order as on your Omarchy bar. A widget it does not know keeps an icon that opens its panel. | **More than a bar.** Notifications, clipboard history, app menu and Alt+Tab with live windows. |
| **It tells you.** Volume, microphone, music, headphones, charger and recordings grow out of the edge of the screen for a moment. | **You choose.** Each of these has a switch, and so have the pills, the icons, the glass and the motion. |
| **Quiet.** While nothing changes, nothing is drawn. | **Safe to try.** If it stops or crashes, everything of Omarchy comes back by itself. |

<table>
<tr>
<td width="50%"><img src="docs/images/quick.png" alt="Quick settings"><br><sub><b>Quick settings</b></sub></td>
<td width="50%"><img src="docs/images/agents.png" alt="Coding agents"><br><sub><b>Coding agents</b>: what is left of each subscription</sub></td>
</tr>
<tr>
<td><img src="docs/images/battery.png" alt="Battery"><br><sub><b>Battery</b>: the last 24 hours, its health, and where charging stops</sub></td>
<td><img src="docs/images/sound.png" alt="Sound"><br><sub><b>Sound</b> with a volume for each program</sub></td>
</tr>
<tr>
<td><img src="docs/images/menu-search.png" alt="Menu and apps"><br><sub><b>Menu and apps</b>, searched together</sub></td>
<td><img src="docs/images/clipboard-picture.png" alt="Clipboard"><br><sub><b>Clipboard</b> with a closer look</sub></td>
</tr>
<tr>
<td><img src="docs/images/volume.png" alt="The volume in a round bowl at the top of the screen"><br><sub><b>Volume and brightness</b> in a bowl with a lit rim</sub></td>
<td><img src="docs/images/headphones.png" alt="Headphones and their charge"><br><sub><b>What has just happened</b>, for a few seconds</sub></td>
</tr>
<tr>
<td><img src="docs/images/note.png" alt="A notification"><br><sub><b>Notifications</b> grow out of the edge of the screen</sub></td>
<td><img src="docs/images/settings.png" alt="Settings"><br><sub><b>Settings</b>: every change applies at once</sub></td>
</tr>
<tr><td colspan="2"><img src="docs/images/windows.png" alt="Alt+Tab"><br><sub><b>Alt+Tab</b> with live windows from all workspaces</sub></td></tr>
</table>

## Install

You need Omarchy 4 with Hyprland on x86_64. (On ARM you would have to build it, and nobody has tried that yet.)

```bash
curl -fsSL https://lucifer046.github.io/hyprisle/install.sh | bash
```

This downloads the newest version, compares it with GitHub's checksum, puts it in `~/.local/bin`, and starts it now and at every
login. Missing packages are installed with pacman, which may ask for your password. The Omarchy bar and dock are only hidden, never removed. You can
[read the script](install.sh) first.

<details>
<summary>Build it yourself instead</summary>

```bash
git clone https://github.com/lucifer046/hyprisle.git
cd hyprisle
./install.sh
```

</details>

<details>
<summary>What it changes, and how to remove it</summary>

- A user service, `hyprisle.service`, and a menu entry, "Hyprisle Settings".
- Four marked lines in `~/.config/omarchy/shell.toml` while it runs, so that Omarchy's panels open below the strip.
- The setting for Omarchy's dock in `shell.json`, which is off while it runs and then goes back to what it was.
- Four small plugins in `~/.config/omarchy/plugins`, switched on in `shell.json` while it runs. They hand the notifications,
  the clipboard, the menu and changes of the volume and the brightness to Hyprisle. A display for these that you have made
  yourself is off meanwhile, and on again afterwards. A copy of the file from before is in `~/.local/state/hyprisle`.

To remove it and get the old bar back:

```bash
curl -fsSL https://lucifer046.github.io/hyprisle/install.sh | bash -s -- --uninstall
```

Your to-dos and settings stay, unless you add `--purge`.

</details>

## Use

| Pill | Shows | Click |
|---|---|---|
| Start | workspaces | Omarchy's menu and your apps; a number goes to that workspace |
| Apps | what is open | goes to the window; the middle button closes it |
| Processor, memory | how busy the computer is | graphics, disk, temperature, network |
| Middle | notifications, volume, what has just happened, timer, music, next event, or the window in use | home panel: player, timer, to-dos, notifications, calendar |
| Extras | tray, coding agents, and every other widget of your Omarchy bar | that menu or panel |
| Status | what your Omarchy bar shows, in its order: weather, network, Bluetooth, sound, display, battery, and the time | a panel for each, quick settings, home |

| Shortcut | |
|---|---|
| `Super` + `Space` | menu and apps |
| `Super` + `Ctrl` + `V` | clipboard: `Enter` pastes, `Shift` + `Enter` copies, `Del` deletes |
| `Alt` + `Tab` | windows: type to filter, a number to jump, `Esc` to stay |
| `Super` + `M` | minimizes the window; a click on its program brings it back |
| `Super` + `,` | does what the newest notification offers |

From a terminal or your own shortcuts:

```
hyprisle toggle          open the home panel, or close it
hyprisle open quick      also: wifi, bluetooth, sound, display, battery, weather, system, agents,
                         notifications, clipboard, menu, windows, settings
hyprisle timer 25        also: 1h 30m, 90s, stop, pause
hyprisle set glass 0.5   change a setting
hyprisle status          what it shows, and how much memory it takes
hyprisle update          look for a new version and install it
```

## Settings

The gear in the quick settings opens them, and so does "Hyprisle Settings" among your apps. `Ctrl` + `F` finds a setting.
Order the pills and choose what is in them, change the glass, the colour, the font and the motion, or give single parts back to
Omarchy.

**Icons.** Five styles, under Appearance: line, solid, two-tone, live and badge. The battery can have one of its own.

**Hiding.** While a window fills the screen the strip is away and the window has the space. A thin line shows where it is and fades
out; touch the edge of the screen there and the strip comes back. Notifications and the volume still show. Under Strip you can choose
never, any window, or always.

**OLED screens.** The strip moves by a pixel or two every three minutes and gets dark after two minutes without you. While it is
away, nothing of it is lit. Under Screen care there is black glass too, whose pixels are off.

They are kept in `~/.config/hyprisle/config.toml`. The panel changes only the line in question, so your own notes stay.
[config.example.toml](packaging/config.example.toml) explains all of them.

## Updates

Hyprisle looks for a new [release](https://github.com/lucifer046/hyprisle/releases) every few hours and installs it when no
panel is open. It checks the file against GitHub's checksum and starts it once before using it. If a new version does not stay
up, the one before comes back. In the settings you can choose to be told only, or switch it off.

## Good to know

- It is on one screen. With several, Hyprland chooses which.
- Arranging several displays, and whatever else is rare, opens Omarchy's own panels. Each of ours has a button for that.
- An icon that a widget draws itself, such as a moving face, cannot be shown: Omarchy keeps its plugins apart. It gets a picture instead: its own `icon.svg` or `icon.png`, or yours in `~/.config/hyprisle/icons`.
- Volume and brightness show in a bowl that grows out of the middle pill, and the microphone in the same place. Omarchy's own display shows only where
  that cannot be seen, as while the menu is open. To have only Omarchy's, switch ours off under "Middle pill". Its other messages stay where they were.
- What has just happened comes out of the middle for a few seconds: another song, headphones, the charger, the end of a timer, a recording, the keyboard
  language, the calendar, the Wi-Fi, something copied. Under "Middle pill" you choose which.
- Memory, with graphics memory counted: about 110 MB after the start, 140 MB in use, about 230 MB with a large panel open.
- It speaks the language of your desktop as far as it can; newer texts are still in English.

## Privacy

There is no account and no tracking. Everything stays in your home folder: to-dos and events in `~/.local/share/hyprisle`,
notifications of the last day in `~/.local/state/hyprisle`. Sign-in codes are never written down.

It uses the internet for three things: the weather (wttr.in, with the place set in Omarchy, or the one that belongs to your
address on the internet), covers of songs if your player names a web address, and new versions from GitHub. To make the bars
dance it listens to what your speakers play, never to the microphone.

## Contribute

```bash
cargo test                                # all tests
cargo run --profile fast -- --render out  # draw every view to pictures, without a desktop
```

[AGENTS.md](AGENTS.md) has the rules and the way around the code, for people and for coding agents.
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how it works and why. Bugs and ideas are welcome in the
[issues](https://github.com/lucifer046/hyprisle/issues).

## Inspired by Smooth

The look and the movement are inspired by [Smooth](https://github.com/fursonek/smooth), a shell for Windows 11 by
[fursonek](https://github.com/fursonek) and its contributors. Hyprisle began from its code and was reworked for Linux and
Hyprland. It is a project of its own and not made or endorsed by them. Thank you!

## Licence

Hyprisle is free software under the [GNU General Public License 3.0](LICENSE), as Smooth is.
[docs/licenses](docs/licenses/README.md) lists where each part comes from, with the licences of all libraries in the program.
