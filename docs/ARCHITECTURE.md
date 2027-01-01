# How Hyprisle works

## Goals

- Everything the Omarchy bar could do, with panels that grow out of the pills.
- Omarchy can be put back with one command, and comes back by itself after a crash.
- No battery is used while nothing moves.

It has failed, even if it runs, when something shows twice without a way to switch it off, when a crash leaves you without a
bar, or when an update of Omarchy breaks it silently.

## Decisions

| Question | Decision | Why |
|---|---|---|
| Drawing | Our own engine on Skia | Every frame is ours. GTK and Iced fight shapes that stretch and melt into each other. |
| Blur | Hyprland's | It is behind the pixels we draw, and costs us nothing. |
| The Omarchy bar | Hidden, not removed | Its panels and shortcuts live in it and keep working. Showing it again cannot fail halfway. |
| Desktop | Hyprland only | Live windows, global shortcuts and the focus rules need its own protocols. |
| One crate | No library parts | The compiler finds everything that is no longer used. |

## The surface

One layer surface at the top, as wide as the screen and as deep as the largest panel. Hyprland stretches a layer while its size
changes, so it never does; it is a single clear pixel. What is drawn is on a subsurface that is only as high as the bowl
for the volume and gets tall while a panel is open. That saves about 40 MB. The input region and the blurred region follow the glass
(`ext-background-effect`).

## The strip

`layout` in `scene.rs` decides where every pill goes. A panel stands where its pill was, as far as the screen allows, and the
others move only as far as they have to. If there is not enough room, everything is measured again in a shorter form. The gap is
Hyprland's `gaps_out`, read at the start and whenever Hyprland has read its files again.

What comes out of the middle pill (`State::hangs`) goes to the exact middle of the screen instead, wherever its pill is, and the
strip takes a shorter form if there is no room at one side. Only where even the clock alone is in the way does a panel give way.

## Icons

Those of the strip are drawn (`signs.rs`), not taken from a font: so they show levels and wear the colours of the theme. Each one is
made of parts, a form, what is cut out of it and what lies beside it, and each of the five sets draws these parts in its own way. A
new one is a line in `art`, and then it is there in all sets. The panels use the same signs. Omarchy names the entries of its menu with glyphs of a font, and `Sign::of` finds ours for them.

## Hiding

`hide.rs` decides from what Hyprland says about the windows on our screen (`Cover` in `desk.rs`). While the strip is away its room
at the edge goes back to the windows; a look at it (`peek`) gives none of it back, so no window moves. A few units of the edge stay in
the input region and call it. Over a window in full screen the layer is on top (`above`) only if the edge should answer there.

The other pills go over the edge, and the one in the middle becomes the line: the same numbers on springs. The line fades out,
and then no frame is drawn, nothing is lit and the computer is not looked at, until something happens.

What stays in one place burns into an OLED screen. So the strip has eight places a pixel or two apart, one for every three minutes;
it goes on with the minute, for which it wakes anyway. Hyprland says when nobody is there (`ext-idle-notify`), and it gets dark.

## Glass

Omarchy has the blur of Hyprland switched off, as a rule, and then sharp letters shine through. A pill lies on the wallpaper, but
a panel lies on windows. So a panel has a tint of its own (`Palette::settle`): almost solid without blur, and with it only as clear
as the grey text allows on the worst background. A test goes through all installed themes, and `--render DIR hard` shows it.

Six numbers (x, y, width, height, corner radius, `hang`) on springs. Shadow, tint, content and rim are all drawn from them, so no
part lags behind another. Views are painted once into a picture and moved as such.

`hang` says how far the glass has melted into the edge of the screen: 0 is a pill, 1 is a U with round shoulders. The place of the
contents does not depend on it (`Shape::rect`); what can be seen and clicked (`Shape::body`) reaches up to the edge. The volume and the
brightness are the same U, only as round as it is wide. Their level is a seventh value on a spring, and its light on the rim is drawn
in every frame, because the rim moves with the glass.

Whatever comes out of the middle by itself is measured in `views::unit`: the height of a pill, a little more on a wide screen and a
little less on a narrow one. So size, rim, signs and letters go together. It arrives on a spring that does not swing (`retreat`).

## What is news

`panels/moments.rs` compares what a source says with what was known before. What was there before the first answer is no news, so
nothing is announced at the start. One shows at a time, and the order is: volume, brightness and microphone, a notification, a timer
that has ended, and then these. One that comes at a bad time is left out and not kept for later: while a panel or a notification is
there, or over a film. The microphone answers a key, so it is a `Level` like the volume and shows over all of them.

## Threads

The loop owns all state. Each source has a thread that sleeps until something is reported and answers with a message.

What cannot report by itself, such as the scale of a display or the health of the battery, is asked for (`facts.rs`) when its panel
opens, after a change, and every few seconds while the battery, the network or the computer is looked at. A second graphics card that
sleeps is only looked at from outside, because a question would wake it. Changes go through Omarchy's own tools, so they are kept
where Omarchy keeps them. A Wi-Fi password goes to its tool through a pipe, never as a word of the command.

Hyprland does not know of Omarchy's recorder, which takes the picture from the graphics driver. So `recorder.rs` watches the file in
which Omarchy writes down the number of that process, and the kernel says when it ends. Of the clipboard's list only the two newest
entries are read when it changes: one more on top means that something was copied, and anything else does not.

## Scrolling

Hyprland reports how far fingers went, with the speed and the direction from its settings already in it. Omarchy sets a factor of 0.4,
because programs make more of these numbers: Chromium takes them times 12, and 120 units for a step of the wheel. So do we (`AXIS` and
`STEP` in `app.rs`), and after the fingers have gone a list goes on along Chromium's curve (`Coast` in `motion.rs`). While it rolls,
nothing in it is under the pointer; a click stops it first and is then for what could be seen.

## The bar of Omarchy

`omarchy.rs` reads which widgets are on it, and again whenever `shell.json` changes. What we have ourselves goes into the status pill
in the same order, known by the last word of its name, because a copy that somebody has made is called `name.audio`. All others go
into the pill beside it and open their own panel. Their icon is a picture, a sign that suits the name, or the one that their code
puts on the button. Omarchy keeps plugins apart on purpose, so we do not reach into theirs for what they draw while they run.

## In place of Omarchy

After the first frame the bar is hidden with `omarchy-toggle-bar`, and a file notes that it was us. `hyprisle bar-back` undoes
everything; systemd runs it (`ExecStopPost`) however the program has ended. A bar that you have hidden yourself stays hidden.

A hidden bar stands just above the screen and asks for no room there. When its height changes while it is hidden, it asks for room
again. If our strip was there first, as after a login, Hyprland then puts the bar below that room, which is exactly on the strip.
So its height is set before it is hidden, and `keep_hidden` looks where it is for eight seconds after the shell has started or its
settings have changed, and hides it once more if it can be seen.

The dock is switched off with Omarchy's own setting (`dock.rs`), after a file notes how it was. All settings of the shell are in one
file, and the shell writes down what it knows. So the dock is switched off once more after the plugins are on, comes back before
they go, and is looked at again after that. Omarchy refuses to minimize without its dock, so Super+M is exchanged in the running
Hyprland like Alt+Tab. The button for it in a title bar still goes to Omarchy and does nothing while the dock is off.

Four plugins in `sources/plugins` run inside of the Omarchy shell. Each counts as a copy of one of Omarchy's own, so the shell
switches one off when the other is on, while everything runs.

- **Notifications.** The shell never lets go of `org.freedesktop.Notifications`, so the plugin hands them on, one line of JSON for
  each event through `$XDG_RUNTIME_DIR/hyprisle-notes.sock`. If we are gone for 25 seconds it switches itself off. What Omarchy
  decided stays: how long one is shown, what may pass while it is quiet, which commands are refused.
- **Clipboard.** Omarchy's code goes on recording; only its window is replaced. One history, one writer. If we do not answer
  within 0.7 seconds, Omarchy's window opens.
- **Menu.** We read Omarchy's menu file and name an entry; Omarchy runs it. Questions that tools ask stay in Omarchy's window.
- **Volume, brightness and microphone.** Each change comes to us with its number, because we cannot see all of them ourselves: a screen with a
  cable, or a volume that is raised in front of the output. If we answer `no`, or not within 0.4 seconds, Omarchy's display
  shows it, as it does everything else. The shell lets several copies of a plugin run at once. So a copy that somebody has made
  is noted in `osd-before`, off while we run, and its code is the one that ours goes on with.

What is shared goes through one thread (`omarchy::share`), one after the other, because quick clicks would overtake each other.

## Alt+Tab

Hyprland's socket says which windows there are, its global shortcuts bring the keys, and `hyprland-toplevel-export-v1` paints a
window into graphics memory that we share. A shader makes it small there; no pixel passes through the processor. One window after
the other, so one large picture is enough for all.

The shortcuts are exchanged in the running Hyprland (`alttab.rs`); no file is changed. The keys come to us from the first press,
although there is something to see only after 90 ms, because letting go of Alt has to be seen.

## Memory of the graphics driver

The driver keeps what was given back. Some seconds after a panel was closed the graphics context is made anew, which takes 30 ms
and cannot be seen, because the strip stays on the screen as it is.

## Settings

`Act::Set(name, value)` changes the entry with that name by way of TOML, so a value that makes no sense changes nothing.
`App::obey` then does what it means outside of the picture. `config::keep` changes one value in the file with `toml_edit` and
leaves notes, order and links alone. A file that could not be read is kept as `config.toml.unreadable`.

## Updates

1. Ask GitHub for the newest release 45 seconds after the start and every 8 hours. The repository is built in (`HYPRISLE_REPO`).
2. Fetch the file, only over HTTPS and only up to 64 MB. Compare size and SHA-256 with what GitHub says.
3. Start it with `--version`. It has to give the right answer.
4. Keep a copy of the running version, note that a new one is being tried, and put it in place in one step.
5. When no panel is open, the process becomes the new version with `exec`. For systemd nothing has ended, so Omarchy's bar does not
   flash up.
6. After 36 seconds it has proved itself. If it starts for the third time before that, the version before takes over, and the
   other one is only offered from then on.

The checksum comes from the same place as the file. It protects against damage on the way, not against somebody who can publish
releases in the repository.

`release.yml` builds on Ubuntu 24.04, because a program built on the newest Arch does not start where the C library is older. The
job that runs code of others can only read; the one that publishes runs nothing else.
