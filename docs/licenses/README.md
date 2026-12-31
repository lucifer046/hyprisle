# Licences

| Part | Licence | Copyright |
|---|---|---|
| Hyprisle as a whole | [GPL-3.0-only](../../LICENSE) | 2026 Hyprisle contributors |
| Parts that began in [Smooth](https://github.com/fursonek/smooth), see below | GPL-3.0-only | 2026 Smooth contributors |
| `src/draw/motion.rs`, `src/draw/color.rs`, `src/draw/geom.rs` | [MIT](smooth-MIT.txt), from Smooth's `motion` and `shapes` | 2026 Smooth contributors |
| The thin icons in `src/draw/signs.rs` | [ISC](lucide-ISC.txt), from [Lucide](https://lucide.dev) | Lucide contributors, and Cole Bemis for Feather |
| The font of the website, `website/assets/adwaita-sans.woff2` | [OFL-1.1](../../website/assets/adwaita-sans-LICENSE.txt) | The Inter and Adwaita Fonts authors |
| Libraries inside the program | [their own](THIRD-PARTY.txt), all of them free to use with the GPL | their authors |

## What comes from Smooth

Much of `src/logic` (dates, typed appointments, text fields, search, storage, languages, releases) and the design of the panels
in `src/panels` and of the drawing in `src/draw` began as code of Smooth. In December 2026 it was taken out of the Windows program,
changed for Linux, Wayland and Hyprland, and cut down to what is used here.

## What is not included

The three plugins in `src/sources/plugins` are our own. They load code of [Omarchy](https://github.com/omacom/omarchy) (MIT) from
where it is installed, and contain none of it. The program uses the fonts and icons on your computer.

## Libraries

[THIRD-PARTY.txt](THIRD-PARTY.txt) has the name, the version and the licence text of everything that is built into the program.
It is part of every release.
