#!/usr/bin/env bash
# Draws the pictures of the README and of the website again, with made-up data. Needs ImageMagick and Omarchy's themes.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
cargo build --profile fast --locked
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cut() { magick "$work/$1.png" -crop "$2" +repage "${@:4}" "$3"; }

# The website shows the strip with each panel open, on a desktop of its own and in the themes that can be chosen there.
panels() {
  local out=website/assets/panels/$1 as=(-quality 86 -define webp:method=6 -define webp:alpha-quality=90) view
  mkdir -p "$out" "$work/$1/omarchy/current/theme"
  cp "/usr/share/omarchy/themes/$1/colors.toml" "$work/$1/omarchy/current/theme/"
  XDG_STATE_HOME=$work/$1 target/fast/hyprisle --render "$work/$1" clear
  for view in home quick menu-search clipboard-picture agents settings windows note; do
    magick "$work/$1/$view.png" -resize 2400x "${as[@]}" "$out/${view%-*}.webp"
  done
  cut "$1/note" 766x290+1237+11 "$out/letter.webp" "${as[@]}"
}
for theme in ethereal tokyo-night catppuccin gruvbox rose-pine matte-black; do panels "$theme" & done
wait

# The README shows them with something of the strip around them.
XDG_STATE_HOME=$work/ethereal target/fast/hyprisle --render "$work/ethereal"
cut ethereal/home 2880x1500+0+0 docs/images/hero.png -resize 1920x1000!
cut ethereal/quick 1100x1014+1762+0 docs/images/quick.png
cut ethereal/menu-search 1560x1118+0+0 docs/images/menu-search.png
cut ethereal/clipboard-picture 1720x1194+488+0 docs/images/clipboard-picture.png
cut ethereal/agents 1100x1218+1252+0 docs/images/agents.png
cut ethereal/settings 1760x1218+468+0 docs/images/settings.png
cut ethereal/windows 2880x1054+0+0 docs/images/windows.png
cut ethereal/note 1100x390+1070+0 docs/images/note.png
