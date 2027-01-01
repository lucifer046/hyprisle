#!/usr/bin/env bash
# Draws the pictures of the README and of the website again, with made-up data. Needs ImageMagick and Omarchy's themes.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
cargo build --profile fast --locked
work=$(mktemp -d)
# With the defaults, not with the settings of whoever draws them.
export XDG_CONFIG_HOME=$work/config
trap 'rm -rf "$work"' EXIT

cut() { magick "$work/$1.png" -crop "$2" +repage "${@:4}" "$3"; }

# The website shows the strip with each panel open, on a desktop of its own and in the themes that can be chosen there.
panels() {
  local out=website/assets/panels/$1 as=(-quality 86 -define webp:method=6 -define webp:alpha-quality=90) view at
  mkdir -p "$out" "$work/$1/omarchy/current/theme"
  cp "/usr/share/omarchy/themes/$1/colors.toml" "$work/$1/omarchy/current/theme/"
  XDG_STATE_HOME=$work/$1 target/fast/hyprisle --render "$work/$1" clear
  for view in home quick sound display battery menu-search clipboard-picture agents settings windows note; do
    magick "$work/$1/$view.png" -resize 2400x "${as[@]}" "$out/${view%-*}.webp"
  done
  # The same strip in each style of icons, one below the other.
  magick "$work/$1"/strip{-line,-solid,-two-tone,,-badge}.png -crop 2880x84+0+0 +repage -append -resize 2400x "${as[@]}" "$out/icons.webp"
  cut "$1/note" 830x301+1025+0 "$out/letter.webp" "${as[@]}"
  # What comes out of the middle, as wide as it is at the edge of the screen, where nothing else is.
  for view in volume mic-off song headphones charger recording calendar copied; do
    at=$(magick "$work/$1/strip-$view.png" -alpha extract -threshold 60% -crop 2880x1+0+0 +repage -format '%@' info:)
    magick "$work/$1/strip-$view.png" -gravity north -crop "${at%%x*}x240+0+0" +repage "${as[@]}" "$out/pop-$view.webp"
  done
}
for theme in gruvbox jade-horse ristretto matte-black rose-pine tokyo-night; do panels "$theme" & done
wait

# The README shows them with something of the strip around them.
XDG_STATE_HOME=$work/gruvbox target/fast/hyprisle --render "$work/gruvbox"
cut gruvbox/home 2880x1500+0+0 docs/images/hero.png -resize 1920x1000!
cut gruvbox/quick 1100x1014+1762+0 docs/images/quick.png
cut gruvbox/battery 1100x1190+1762+0 docs/images/battery.png
cut gruvbox/sound 1100x1218+1762+0 docs/images/sound.png
cut gruvbox/menu-search 1560x1118+0+0 docs/images/menu-search.png
cut gruvbox/clipboard-picture 1720x1194+580+0 docs/images/clipboard-picture.png
cut gruvbox/agents 1100x1218+1218+0 docs/images/agents.png
cut gruvbox/settings 1840x1338+520+0 docs/images/settings.png
cut gruvbox/windows 2880x1054+0+0 docs/images/windows.png
cut gruvbox/note 1100x390+890+0 docs/images/note.png
cut gruvbox/strip-volume 1100x260+890+0 docs/images/volume.png
cut gruvbox/strip-headphones 1100x260+890+0 docs/images/headphones.png
