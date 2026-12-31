#!/usr/bin/env bash
# Installs Hyprisle for the user who runs this:
#
#   curl -fsSL https://lucifer046.github.io/hyprisle/install.sh | bash
#
# That takes the finished program from the newest release. Run from a copy of the repository, it builds the program
# instead. While Hyprisle runs, the bar and the dock of Omarchy are hidden and its notifications, clipboard history and menu open
# in Hyprisle.
set -euo pipefail

REPO=${HYPRISLE_REPO:-lucifer046/hyprisle}
# This file. Nothing if it is read from a pipe, which only shows out here: in a function there is always some name.
SELF=${BASH_SOURCE[0]:-}

usage() {
  cat <<'TEXT'
Usage: install.sh [--yes] [--no-start] [--download]
       install.sh --uninstall [--purge]

  --yes        do not ask before installing missing packages
  --no-start   install only, do not start it and do not start it at login
  --download   take the finished program, even in a copy of the repository
  --uninstall  remove Hyprisle and give the bar back to Omarchy
  --purge      with --uninstall: also delete settings, to-dos and events

After "curl ... | bash", options go behind "-s --":  curl ... | bash -s -- --uninstall
TEXT
}
say() { printf '\033[1;36m::\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mxx\033[0m %s\n' "$*" >&2; exit 1; }
fetch() { curl -fsSL --proto '=https' --retry 2 --connect-timeout 15 "$@"; }

# What the release says about the program: its version, its address and its checksum.
newest() {
  local about
  about=$(fetch "https://api.github.com/repos/$REPO/releases/latest") || fail "GitHub did not say which version is the newest. Try again in a few minutes."
  tag=$(sed -n 's/^  "tag_name": "\(v[0-9A-Za-z.-]*\)".*/\1/p' <<<"$about")
  sum=$(awk -F'"' '/^      "name":/ {on = ($4 == "hyprisle-x86_64")} on && /^      "digest":/ {sub("sha256:", "", $4); print $4; exit}' <<<"$about")
  [[ -n $tag && $sum =~ ^[0-9a-f]{64}$ ]] || fail "The newest release has no program for this computer."
}

# Puts the finished program and the files around it into $root, laid out as in the repository.
download() {
  [[ $(uname -m) == x86_64 ]] || fail "There is no finished program for $(uname -m). Build it: git clone https://github.com/$REPO, then run ./install.sh in it."
  newest
  say "Downloading Hyprisle ${tag#v}"
  mkdir -p "$root/packaging"
  local f
  for f in hyprisle.desktop hyprisle.svg hyprisle.service config.example.toml; do
    fetch -o "$root/packaging/$f" "https://raw.githubusercontent.com/$REPO/$tag/packaging/$f" || fail "The download stopped. Nothing was changed."
  done
  fetch -o "$root/hyprisle" "https://github.com/$REPO/releases/download/$tag/hyprisle-x86_64" || fail "The download stopped. Nothing was changed."
  sha256sum --check --quiet --status <<<"$sum  $root/hyprisle" || fail "The download is damaged: its checksum is not the one GitHub has. Nothing was changed."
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
  say "Building. The first time this takes a few minutes."
  (cd "$root" && cargo build --release --locked)
  program=$root/target/release/hyprisle
}

packages() {
  local p missing=() need=(curl freetype2 fontconfig libglvnd mesa libpulse libxkbcommon systemd-libs wayland)
  ((ready)) || need+=(gcc pkgconf)
  for p in "${need[@]}"; do
    pacman -T "$p" >/dev/null || missing+=("$p")
  done
  ((ready)) || command -v cargo >/dev/null || missing+=(rust)
  if ((${#missing[@]})); then
    say "These packages are missing: ${missing[*]}"
    if ((!yes)); then
      local answer
      read -rp "   Install them with pacman? [Y/n] " answer </dev/tty || fail "Nobody to ask. Use --yes."
      [[ ${answer:-y} == [Yy]* ]] || fail "Nothing was changed."
    fi
    sudo pacman -S --needed --noconfirm "${missing[@]}" </dev/tty
  fi
  [[ $(fc-list : family) == *'Nerd Font'* ]] || say "No Nerd Font was found, so there will be no icons. One is: sudo pacman -S ttf-jetbrains-mono-nerd"
}

put_in_place() {
  local bin=$HOME/.local/bin config=${XDG_CONFIG_HOME:-$HOME/.config} data=${XDG_DATA_HOME:-$HOME/.local/share}
  # Tried out beside the one that may be running, which is only then replaced.
  install -Dm755 "$program" "$bin/.hyprisle-new"
  if ! "$bin/.hyprisle-new" --version >/dev/null; then
    rm -f "$bin/.hyprisle-new"
    fail "The program does not start on this computer, so it was not installed."
  fi
  mv -f "$bin/.hyprisle-new" "$bin/hyprisle"
  sed "s|@BIN@|$bin|" "$root/packaging/hyprisle.desktop" | install -Dm644 /dev/stdin "$data/applications/hyprisle.desktop"
  install -Dm644 "$root/packaging/hyprisle.svg" "$data/icons/hicolor/scalable/apps/hyprisle.svg"
  install -Dm644 "$root/packaging/hyprisle.service" "$config/systemd/user/hyprisle.service"
  install -Dm644 "$root/packaging/config.example.toml" "$config/hyprisle/config.example.toml"
  say "Installed: $bin/hyprisle"
  systemctl --user daemon-reload

  if ((!start)); then
    say "Start it with: systemctl --user enable --now hyprisle"
    return
  fi
  systemctl --user enable --quiet hyprisle
  systemctl --user restart hyprisle
  for _ in {1..20}; do
    if "$bin/hyprisle" status >/dev/null 2>&1; then
      say "Hyprisle runs in place of the Omarchy bar, and will start by itself when you log in."
      say "The old bar, dock, notifications, clipboard, menu and Alt+Tab come back when it stops: systemctl --user stop hyprisle"
      say "Click a pill to open it. The settings are among your apps, as Hyprisle Settings."
      [[ :$PATH: == *":$bin:"* ]] || say "$bin is not in your PATH, so the command is $bin/hyprisle"
      return
    fi
    sleep 0.25
  done
  systemctl --user status --no-pager --lines=15 hyprisle || true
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
  local a start=1 yes=0 ready=0 gone=0 purge=0 root program tag sum
  for a in "$@"; do
    case $a in
      --no-start) start=0 ;;
      --yes | -y) yes=1 ;;
      --download) ready=1 ;;
      --uninstall) gone=1 ;;
      --purge) purge=1 ;;
      --help | -h) usage; exit 0 ;;
      *) usage >&2; exit 2 ;;
    esac
  done
  ((!purge || gone)) || { usage >&2; exit 2; }
  [[ $EUID -ne 0 ]] || fail "Run this as yourself, not as root. It asks for your password only if packages are missing."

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
