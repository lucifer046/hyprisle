#!/usr/bin/env bash
# Removes Hyprisle again and gives the bar, the dock, the notifications, the clipboard, the menu, the volume display and Alt+Tab back to Omarchy. Settings, to-dos and events stay, unless --purge is given.
set -euo pipefail

purge=0
case ${1:-} in
  '') ;;
  --purge) purge=1 ;;
  *) echo "Usage: packaging/uninstall.sh [--purge]   (--purge also deletes settings, to-dos and events)"; exit 2 ;;
esac

config=${XDG_CONFIG_HOME:-$HOME/.config}
data=${XDG_DATA_HOME:-$HOME/.local/share}
systemctl --user disable --now hyprisle 2>/dev/null || true
# The service has done this already, unless it was changed or never ran.
[[ ! -x $HOME/.local/bin/hyprisle ]] || "$HOME/.local/bin/hyprisle" bar-back || true
# Our plugins for the notifications, the clipboard, the menu and the volume; Omarchy's own are on again.
for plugin in "$config"/omarchy/plugins/hyprisle.{notifications,clipboard,menu,osd}; do
  [[ -d $plugin ]] || continue
  rm -f "$plugin/manifest.json" "$plugin"/v-*/{Service,Clipboard,Menu,Osd}.qml
  rmdir "$plugin"/v-* 2>/dev/null || true
  rmdir "$plugin" 2>/dev/null || true
  gone=1
done
[[ -z ${gone:-} ]] || omarchy-shell -q shell rescanPlugins || true
rm -f "$HOME/.local/bin/hyprisle" "$data/applications/hyprisle.desktop" "$data/icons/hicolor/scalable/apps/hyprisle.svg" "$config/systemd/user/hyprisle.service" "$config/hyprisle/config.example.toml"
systemctl --user daemon-reload
rmdir "$config/hyprisle" 2>/dev/null || true
rm -rf "${XDG_STATE_HOME:-$HOME/.local/state}/hyprisle"
if ((purge)); then
  rm -rf "$config/hyprisle" "$data/hyprisle"
  echo "Hyprisle is gone, with everything it had saved."
else
  echo "Hyprisle is gone. Your settings, to-dos and events are kept in $config/hyprisle and $data/hyprisle."
fi
