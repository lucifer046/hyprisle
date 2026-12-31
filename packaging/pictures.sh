#!/usr/bin/env bash
# Draws the pictures of the README and of the website again, with made-up data. Needs ImageMagick and Omarchy's themes.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
cargo build --profile fast --locked
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cut() { magick "$work/$1.png" -crop "$2" +repage "${@:4}" "$3"; }

# The website shows each panel in the themes that can be chosen there. The places are those of `--render`.
panels() {
  local out=website/assets/panels/$1 as=(-quality 84 -define webp:method=6)
  mkdir -p "$out" "$work/$1/omarchy/current/theme"
  cp "/usr/share/omarchy/themes/$1/colors.toml" "$work/$1/omarchy/current/theme/"
  XDG_STATE_HOME=$work/$1 target/fast/hyprisle --render "$work/$1"
  cut "$1/home" 910x1426+1057+11 "$out/home.webp" -resize 766x "${as[@]}"
  cut "$1/quick" 766x914+1929+11 "$out/quick.webp" "${as[@]}"
  cut "$1/menu-search" 1382x1018+37+11 "$out/menu.webp" "${as[@]}"
  cut "$1/clipboard-picture" 1518x1094+589+11 "$out/clipboard.webp" "${as[@]}"
  cut "$1/agents" 798x1118+1403+11 "$out/agents.webp" "${as[@]}"
  cut "$1/settings" 1558x1118+569+11 "$out/settings.webp" "${as[@]}"
  cut "$1/windows" 1898x954+329+11 "$out/windows.webp" "${as[@]}"
  cut "$1/note" 766x290+1237+11 "$out/note.webp" "${as[@]}"
}
for theme in ethereal tokyo-night catppuccin gruvbox rose-pine matte-black; do panels "$theme" & done
wait

# The README shows them with something of the strip around them.
cut ethereal/home 2880x1500+0+0 docs/images/hero.png -resize 1920x1000!
cut ethereal/quick 1100x1014+1762+0 docs/images/quick.png
cut ethereal/menu-search 1560x1118+0+0 docs/images/menu-search.png
cut ethereal/clipboard-picture 1720x1194+488+0 docs/images/clipboard-picture.png
cut ethereal/agents 1100x1218+1252+0 docs/images/agents.png
cut ethereal/settings 1760x1218+468+0 docs/images/settings.png
cut ethereal/windows 2880x1054+0+0 docs/images/windows.png
cut ethereal/note 1100x390+1070+0 docs/images/note.png
