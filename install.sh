#!/usr/bin/env bash
# Installs Hyprisle for the user who runs this:
#
#   curl -fsSL https://lucifer046.github.io/hyprisle/install.sh | bash
#
# That takes the finished program from the newest release. Run from a copy of the repository, it builds the program
# instead. While Hyprisle runs, the bar and the dock of Omarchy are hidden and its notifications, clipboard history, menu and
# changes of the volume and the brightness show in Hyprisle.
#
# Whatever is missing on this computer is installed with pacman. The only thing it may ask for is your password, and it never
# waits for anything without an end: it either goes on or says what to do.
set -euo pipefail

REPO=${HYPRISLE_REPO:-lucifer046/hyprisle}
# This file. Nothing if it is read from a pipe, which only shows out here: in a function there is always some name.
SELF=${BASH_SOURCE[0]:-}

usage() {
  cat <<'TEXT'
Usage: install.sh [--yes] [--no-start] [--download]
       install.sh --uninstall [--purge]

  --yes        nothing is asked any more; this is still here for older instructions
  --no-start   install only, do not start it and do not start it at login
  --download   take the finished program, even in a copy of the repository
  --uninstall  remove Hyprisle and give the bar back to Omarchy
  --purge      with --uninstall: also delete settings, to-dos and events

After "curl ... | bash", options go behind "-s --":  curl ... | bash -s -- --uninstall
TEXT
}
say() { printf '\033[1;36m::\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mxx\033[0m %s\n' "$*" >&2; exit 1; }
# Gives up on a connection that has gone to sleep.
fetch() { curl -fsSL --proto '=https' --retry 3 --retry-delay 2 --retry-all-errors --connect-timeout 15 --speed-limit 1000 --speed-time 20 --max-time 600 "$@"; }

# What the release says about the program: its version and its checksum.
newest() {
  local about to
  tag='' sum=''
  if about=$(fetch --max-time 30 "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null); then
    tag=$(sed -n 's/^  "tag_name": "\(v[0-9A-Za-z.-]*\)".*/\1/p' <<<"$about")
    sum=$(awk -F'"' '/^      "name":/ {on = ($4 == "hyprisle-x86_64")} on && /^      "digest":/ {sub("sha256:", "", $4); print $4; exit}' <<<"$about")
  fi
  if [[ -z $tag || ! $sum =~ ^[0-9a-f]{64}$ ]]; then
    # GitHub answers only so many questions an hour for each address. Its pages can still be read.
    to=$(fetch --max-time 30 -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" 2>/dev/null) || fail "GitHub cannot be reached. Is this computer online? Hyprisle was not installed."
    tag=${to##*/}
    [[ $tag =~ ^v[0-9A-Za-z.-]+$ ]] || fail "There is no release to install yet."
    sum=$(fetch --max-time 30 "https://github.com/$REPO/releases/download/$tag/hyprisle-x86_64.sha256" 2>/dev/null | cut -c1-64) || true
  fi
  [[ $sum =~ ^[0-9a-f]{64}$ ]] || fail "GitHub did not say what the checksum of the newest version is. Try again in an hour. Hyprisle was not installed."
}

# Puts the finished program and the files around it into $root, laid out as in the repository.
download() {
  [[ $(uname -m) == x86_64 ]] || fail "There is no finished program for $(uname -m). Build it: git clone https://github.com/$REPO, then run ./install.sh in it."
  newest
  say "Downloading Hyprisle ${tag#v}"
  mkdir -p "$root/packaging"
  local f
  for f in hyprisle.desktop hyprisle.svg hyprisle.service config.example.toml; do
    fetch -o "$root/packaging/$f" "https://raw.githubusercontent.com/$REPO/$tag/packaging/$f" || fail "The download stopped. Hyprisle was not installed."
  done
  fetch -o "$root/hyprisle" "https://github.com/$REPO/releases/download/$tag/hyprisle-x86_64" || fail "The download stopped. Hyprisle was not installed."
  sha256sum --check --quiet --status <<<"$sum  $root/hyprisle" || fail "The download is damaged: its checksum is not the one GitHub has. Hyprisle was not installed."
  program=$root/hyprisle
}

build() {
  # Where new versions come from: the repository this folder was cloned from.
  local origin
  origin=$(git -C "$root" remote get-url origin 2>/dev/null || true)
  if [[ $origin =~ ^(https://|git@|ssh://git@)github\.com[:/]([A-Za-z0-9._-]+/[A-Za-z0-9._-]+)$ ]]; then
    export HYPRISLE_REPO=${BASH_REMATCH[2]%.git}
  else
    say "This folder does not come from GitHub, so Hyprisle will not be able to update itself."
  fi
  # Rustup alone brings no compiler.
  if ! cargo --version >/dev/null 2>&1 && command -v rustup >/dev/null; then
    say "Fetching the Rust compiler"
    rustup default stable </dev/null
  fi
  say "Building. The first time this takes a few minutes."
  (cd "$root" && cargo build --release --locked </dev/null) || fail "It could not be built. The lines above say why. The finished program: ./install.sh --download"
  program=$root/target/release/hyprisle
}

# Finds out how to become root, and asks for the password here, once. The answer is in $by.
become_root() {
  if command -v sudo >/dev/null && sudo -n true 2>/dev/null; then
    by=sudo
  elif command -v sudo >/dev/null && { : </dev/tty; } 2>/dev/null; then
    sudo -v </dev/null && by=sudo
  elif command -v pkexec >/dev/null && [[ -n ${WAYLAND_DISPLAY:-}${DISPLAY:-} ]]; then
    by=pkexec
  else
    return 1
  fi
}

# Somebody else may be installing something right now.
pacman_is_free() {
  local i
  for ((i = 0; i < 60; i++)); do
    [[ -e /var/lib/pacman/db.lck ]] || return 0
    if ! pgrep -x 'pacman|yay|paru|pamac.*|packagekitd' >/dev/null; then
      sleep 1
      [[ -e /var/lib/pacman/db.lck ]] || return 0
      why="Pacman was interrupted once and left its lock behind. Remove it: sudo rm /var/lib/pacman/db.lck"
      return 1
    fi
    ((i)) || say "Waiting for another program that installs something, for up to two minutes"
    sleep 2
  done
  why="Another program is still installing something."
  return 1
}

# It gets no answers from us, so it cannot wait for one.
add() {
  pacman_is_free && "$by" pacman -S --noconfirm --needed "$@" </dev/null
}

# Without the first ones Hyprisle does not start. Without one of the others a part of it does nothing.
packages() {
  local p missing=() wanted=() not=() need=(coreutils curl freetype2 fontconfig gcc-libs libglvnd mesa libpulse libxkbcommon systemd-libs wayland)
  ((ready)) || need+=(gcc pkgconf)
  for p in "${need[@]}"; do
    pacman -T "$p" >/dev/null || missing+=("$p")
  done
  ((ready)) || command -v cargo >/dev/null || missing+=(rust)
  # Looked for by the program and not by the package, because somebody may have it from another one.
  for p in gsettings:glib2 nmcli:networkmanager bluetoothctl:bluez-utils brightnessctl:brightnessctl powerprofilesctl:power-profiles-daemon \
    pw-play:pipewire-audio notify-send:libnotify wl-copy:wl-clipboard wtype:wtype xdg-open:xdg-utils hyprpicker:hyprpicker; do
    command -v "${p%:*}" >/dev/null || wanted+=("${p#*:}")
  done
  [[ -e /usr/share/sounds/freedesktop/stereo/complete.oga ]] || wanted+=(sound-theme-freedesktop)
  [[ $(fc-list : family 2>/dev/null) == *'Nerd Font'* ]] || wanted+=(ttf-jetbrains-mono-nerd)
  ((${#missing[@]} + ${#wanted[@]})) || return 0

  say "Installing what is missing: $(echo "${missing[@]}" "${wanted[@]}")"
  local by='' why="Mostly the lists of pacman are too old. Update the computer: omarchy update"
  if ! become_root; then
    ((!${#missing[@]})) || fail "Your password is needed to install packages. Run this in a terminal, or first: sudo pacman -S --needed ${missing[*]}"
    not=("${wanted[@]}")
  elif ! add "${missing[@]}" "${wanted[@]}"; then
    # One that cannot be had must not keep the others away.
    ((!${#missing[@]})) || add "${missing[@]}" || fail "Pacman could not install: ${missing[*]}. $why. Then run this again. Hyprisle was not installed."
    for p in "${wanted[@]}"; do
      # Without its lock, or without a password, the next one will not work either.
      [[ $why == Mostly* ]] && add "$p" || not+=("$p")
    done
  fi
  if ((${#not[@]})); then
    say "Going on without some programs. Until you install them, a part of Hyprisle does nothing: sudo pacman -S --needed ${not[*]}"
  fi
}

put_in_place() {
  local bin=$HOME/.local/bin config=${XDG_CONFIG_HOME:-$HOME/.config} data=${XDG_DATA_HOME:-$HOME/.local/share}
  # Tried out beside the one that may be running, which is only then replaced.
  install -Dm755 "$program" "$bin/.hyprisle-new"
  if ! "$bin/.hyprisle-new" --version >/dev/null; then
    local lack
    lack=$(ldd "$bin/.hyprisle-new" 2>/dev/null | awk '/not found/ {print $1}' | sort -u | tr '\n' ' ') || true
    rm -f "$bin/.hyprisle-new"
    fail "The program does not start on this computer, so it was not installed.${lack:+ These are missing: ${lack% }.} Update the computer (omarchy update), then run this again."
  fi
  mv -f "$bin/.hyprisle-new" "$bin/hyprisle"
  sed "s|@BIN@|$bin|" "$root/packaging/hyprisle.desktop" | install -Dm644 /dev/stdin "$data/applications/hyprisle.desktop"
  install -Dm644 "$root/packaging/hyprisle.svg" "$data/icons/hicolor/scalable/apps/hyprisle.svg"
  install -Dm644 "$root/packaging/hyprisle.service" "$config/systemd/user/hyprisle.service"
  install -Dm644 "$root/packaging/config.example.toml" "$config/hyprisle/config.example.toml"
  say "Installed: $bin/hyprisle"
  local user=(timeout 30 systemctl --user)
  "${user[@]}" daemon-reload 2>/dev/null || true

  if ((!start)); then
    say "Start it with: systemctl --user enable --now hyprisle"
    return
  fi
  if ! "${user[@]}" enable --quiet hyprisle 2>/dev/null; then
    # Nobody is logged in here, as in a container or over SSH. This is what `enable` does.
    mkdir -p "$config/systemd/user/graphical-session.target.wants"
    ln -sfn ../hyprisle.service "$config/systemd/user/graphical-session.target.wants/hyprisle.service"
  fi
  if ! "${user[@]}" is-active --quiet graphical-session.target 2>/dev/null; then
    say "Hyprland does not run here right now. Hyprisle will start by itself when you log in to it."
    return
  fi
  "${user[@]}" restart hyprisle || say "It takes long to start."
  for _ in {1..20}; do
    if "$bin/hyprisle" status >/dev/null 2>&1; then
      say "Hyprisle runs in place of the Omarchy bar, and will start by itself when you log in."
      say "The old bar, dock, notifications, clipboard, menu, volume display and Alt+Tab come back when it stops: systemctl --user stop hyprisle"
      say "Click a pill to open it. The settings are among your apps, as Hyprisle Settings."
      [[ :$PATH: == *":$bin:"* ]] || say "$bin is not in your PATH, so the command is $bin/hyprisle"
      return
    fi
    sleep 0.25
  done
  "${user[@]}" status --no-pager --lines=15 hyprisle || true
  fail "Hyprisle is installed but did not start. The lines above say why."
}

remove() {
  local script=$root/packaging/uninstall.sh
  if ((ready)); then
    script=$root/uninstall.sh
    fetch -o "$script" "https://raw.githubusercontent.com/$REPO/main/packaging/uninstall.sh" || fail "The download stopped. Nothing was changed."
  fi
  if ((purge)); then bash "$script" --purge; else bash "$script"; fi
}

# All of it is read before any of it runs, so a download that breaks off does nothing.
main() {
  local a start=1 ready=0 gone=0 purge=0 root program tag sum
  for a in "$@"; do
    case $a in
      --no-start) start=0 ;;
      --yes | -y) ;;
      --download) ready=1 ;;
      --uninstall) gone=1 ;;
      --purge) purge=1 ;;
      --help | -h) usage; exit 0 ;;
      *) usage >&2; exit 2 ;;
    esac
  done
  ((!purge || gone)) || { usage >&2; exit 2; }
  [[ $EUID -ne 0 ]] || fail "Run this as yourself, not as root. It asks for your password if packages are missing."

  root=
  [[ ! -f $SELF ]] || root=$(dirname "$(readlink -f "$SELF")")
  # Read from a pipe, or saved on its own.
  [[ -n $root && -f $root/Cargo.toml && -f $root/src/app.rs ]] || ready=1
  if ((ready)); then
    root=$(mktemp -d)
    trap "rm -rf '$root'" EXIT
  fi
  if ((gone)); then
    remove
    return
  fi

  [[ $(uname -m) == x86_64 || $(uname -m) == aarch64 ]] || fail "This only works on x86_64 and aarch64."
  command -v pacman >/dev/null || fail "This installer is made for Omarchy and other systems based on Arch."
  command -v Hyprland >/dev/null || fail "Hyprland was not found. Hyprisle needs it."
  packages
  if ((ready)); then download; else build; fi
  put_in_place
}
main "$@"
