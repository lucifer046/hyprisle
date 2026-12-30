#!/bin/bash
# Does the menu of Hyprisle find the same things as the one of Omarchy that is installed? Needs node.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
omarchy=${OMARCHY_PATH:-/usr/share/omarchy}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
file=$omarchy/default/omarchy/omarchy-menu.jsonc
node menu_check.js "$omarchy/shell/plugins/menu/MenuModel.js" "$file" "$dir"
MENU=$file LIVE=$dir/live.json FOUND=$dir/found.json cargo test --profile fast the_same_as_omarchy -- --ignored --nocapture
