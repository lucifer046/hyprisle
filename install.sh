#!/usr/bin/env bash
# Builds Hyprisle and installs it for the user who runs this. While it runs, the bar of Omarchy is hidden
# and its notifications, clipboard history and menu open in Hyprisle.
set -euo pipefail

usage() {
  cat <<'TEXT'
Usage: ./install.sh [--no-start] [--yes]

  --no-start   install only, do not start it and do not start it at login
  --yes        do not ask before installing missing packages
TEXT
}
say() { printf '\033[1;36m::\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mxx\033[0m %s\n' "$*" >&2; exit 1; }

start=1 yes=0
for a in "$@"; do
  case $a in
    --no-start) start=0 ;;
    --yes | -y) yes=1 ;;
    --help | -h) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done

cd "$(dirname "$(readlink -f "$0")")"
[[ -f Cargo.toml && -f src/app.rs ]] || fail "Run this from the folder of the repository."
[[ $EUID -ne 0 ]] || fail "Run this as yourself, not as root. It asks for your password only if packages are missing."
[[ $(uname -m) == x86_64 || $(uname -m) == aarch64 ]] || fail "This only works on x86_64 and aarch64."
command -v pacman >/dev/null || fail "This installer is made for Omarchy and other systems based on Arch."
command -v Hyprland >/dev/null || fail "Hyprland was not found. Hyprisle needs it."

# --- packages ---
missing=()
for p in gcc pkgconf curl freetype2 fontconfig libglvnd mesa libpulse libxkbcommon systemd-libs wayland; do
  pacman -T "$p" >/dev/null || missing+=("$p")
done
command -v cargo >/dev/null || missing+=(rust)
if ((${#missing[@]})); then
  say "These packages are missing: ${missing[*]}"
  if ((!yes)); then
    read -rp "   Install them with pacman? [Y/n] " answer </dev/tty || fail "Nobody to ask. Use --yes."
    [[ ${answer:-y} == [Yy]* ]] || fail "Nothing was changed."
  fi
  sudo pacman -S --needed --noconfirm "${missing[@]}"
fi
[[ $(fc-list : family) == *'Nerd Font'* ]] || say "No Nerd Font was found, so there will be no icons. One is: sudo pacman -S ttf-jetbrains-mono-nerd"

# --- build ---
# Where new versions come from: the repository this folder was cloned from.
origin=$(git remote get-url origin 2>/dev/null || true)
if [[ $origin =~ ^(https://|git@|ssh://git@)github\.com[:/]([A-Za-z0-9._-]+/[A-Za-z0-9._-]+)$ ]]; then
  export HYPRISLE_REPO=${BASH_REMATCH[2]%.git}
else
  say "This folder does not come from GitHub, so Hyprisle will not be able to update itself."
fi
say "Building. The first time this takes a few minutes."
cargo build --release --locked

# --- install ---
bin=$HOME/.local/bin
config=${XDG_CONFIG_HOME:-$HOME/.config}
data=${XDG_DATA_HOME:-$HOME/.local/share}
install -Dm755 target/release/hyprisle "$bin/hyprisle"
sed "s|@BIN@|$bin|" packaging/hyprisle.desktop | install -Dm644 /dev/stdin "$data/applications/hyprisle.desktop"
install -Dm644 packaging/hyprisle.svg "$data/icons/hicolor/scalable/apps/hyprisle.svg"
install -Dm644 packaging/hyprisle.service "$config/systemd/user/hyprisle.service"
install -Dm644 packaging/config.example.toml "$config/hyprisle/config.example.toml"
say "Installed: $bin/hyprisle"
systemctl --user daemon-reload

if ((!start)); then
  say "Start it with: systemctl --user enable --now hyprisle"
  exit 0
fi
systemctl --user enable --quiet hyprisle
systemctl --user restart hyprisle
for _ in {1..20}; do
  if state=$("$bin/hyprisle" status 2>/dev/null); then
    say "Hyprisle runs in place of the Omarchy bar, and will start by itself when you log in."
    say "The old bar, notifications, clipboard, menu and Alt+Tab come back when it stops: systemctl --user stop hyprisle"
    sed 's/^/   /' <<<"$state"
    [[ :$PATH: == *":$bin:"* ]] || say "$bin is not in your PATH, so the command is $bin/hyprisle"
    exit 0
  fi
  sleep 0.25
done
systemctl --user status --no-pager --lines=15 hyprisle || true
fail "Hyprisle is installed but did not start. The lines above say why."
