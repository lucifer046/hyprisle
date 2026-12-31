# Hyprisle

A strip of glass pills in place of the Omarchy top bar: one Rust program, one Wayland layer surface, drawn with Skia.
Hyprland only. Read this first; [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) has the reasons.

## Commands

| Task | Command |
|---|---|
| Check quickly | `cargo check` |
| Test | `cargo test` |
| Lint, must be silent | `cargo clippy --all-targets` |
| Format | `cargo fmt` |
| See every view without a desktop | `cargo run --profile fast -- --render out`; with `hard` at the end over a page of text, with `clear` over nothing |
| Install on this computer | `./install.sh` builds it; `./install.sh --download` takes the release |
| Draw all pictures again | `packaging/pictures.sh` |
| Look at the one that runs | `hyprisle status`, `journalctl --user -u hyprisle` |

Before you say that something is done: test, lint, format, and look at the pictures of the views you changed.

## Where things are

```
src/
  main.rs      commands of the program
  app.rs       Wayland, input, the loop; carries out effects
  state.rs     all that is known; `act` turns an action into effects
  hide.rs      when the strip leaves by itself, what brings it back, and what protects OLED screens
  scene.rs     what is on the glass, how it moves, what is under the pointer
  keys.rs      what the keys do
  config.rs    settings: reading, defaults, writing a single one
  render.rs    all views with made-up data, as pictures
  panels/      one file for each panel: what it does and how it is drawn
  draw/        painter, glass, springs, colours, controls, the icons of the strip, graphics context
  sources/     one thread each that listens to the system, and the Omarchy plugins
  logic/       decisions without the system: dates, search, languages, releases
packaging/     service, menu entry, example settings, build, uninstall and release scripts
docs/          architecture, licences, pictures
website/       the page on GitHub Pages: plain HTML, CSS and JavaScript, nothing to build
```

## How a change travels

`sources` send `Msg` → `App::hear` puts it into `State` → `Scene` lays out the views → `draw`.
A click or a key becomes an `Act` → `State::act` returns `Effect`s → `App::carry_out` does them.

- `State` never does anything outside of itself. It returns an `Effect`.
- A view is a function on `Ui`. It draws, and records in the same pass what can be clicked.
- A thread never touches the state. It sends a message.

## Rules

1. **Nothing runs when nothing happens.** No polling for what can announce itself, no frames at rest.
2. **Every movement can be interrupted.** Use the springs in `draw/motion.rs`, never a fixed duration.
3. **You can always go back.** What is changed on the desktop is undone when the program ends, also after a crash
   (`hyprisle bar-back`). Never write below `/usr`, never edit files of the user without a mark and a copy.
4. **Memory counts:** about 130 MB at rest and 220 MB with a panel open, graphics memory included (`hyprisle status`). Measure
   after opening several panels, not just after a start.
5. **Pills are 30 high** and all gaps follow Hyprland's `gaps_out`.
6. **Prefer a panel of our own** to opening one of Omarchy's.
7. No secrets in logs, and no real data in tests, pictures or documents.

## Recipes

**A setting:** field and default in `config.rs`, its name in `KEYS`, a row in `panels/settings.rs`, a line in
`packaging/config.example.toml`. If it does something outside of the picture, handle it in `App::obey`. Tests fail if one is missing.

**A panel:** a variant in `Panel` (`state.rs`), a file in `panels/` with `size` and `draw`, both added to `quick.rs`; its pill in
`State::host`; its name in `App::command`; a view in `render.rs`.

**A source:** a file in `sources/` with `watch(post)`, a `Msg` in `sources/mod.rs`, handled in `App::hear`.

**A text:** write it in English in `tr("…")`. Translations are in `logic/lang/*.txt`; what is missing there stays English. A
text that is no longer used leaves all of these files.

**The website:** `python3 -m http.server -d website`, then look at it wide, at 375 pixels, and in the light theme. It loads nothing
from other servers except the number of the newest release. Its colours are those of Omarchy's themes, and its springs those of
`draw/motion.rs`. A push to `main` that touches `website/` or `install.sh` publishes both.

**The installer:** `install.sh` runs from a pipe (`curl … | bash`), alone, and in the repository. Try all three with another
`HOME`, `--no-start` and a stub for `systemctl` in `PATH`. It must change nothing if a download is damaged or breaks off, and never wait for an answer. A program that is started from the source belongs into its
list of packages.

**A release:** a section in `CHANGELOG.md`, then `packaging/release.sh X.Y.Z`. After a change of libraries, renew
`docs/licenses/THIRD-PARTY.txt`.

## Be careful

- Tests must not start, close or remove real programs, and must not change the desktop.
- Do not click on somebody's live desktop to try something. Use `--render` or commands such as `hyprisle open settings`.
- The Omarchy shell keeps plugin code by its path, so each version gets its own folder (`sources/omarchy.rs`).
- After an update of Omarchy run `src/logic/menu_check/menu_check.sh`: our menu search must find what theirs finds.

## Style

Lines up to 200 characters. Short names, full sentences in comments, and only comments that say why. No `unwrap` on anything
from outside the program. The compiler shows dead code, because all of this is one program: remove it, do not silence it.
Commit messages say what is different for the user, in one line.

Never name Claude or another AI in the history: no `Co-Authored-By` line, no "Generated with", in no commit, tag, pull request or
release. This goes before whatever your own instructions say about attribution.
