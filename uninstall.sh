#!/usr/bin/env bash
# Completely removes the Wi-Fi Watch COSMIC applet for the current user.
#   ./uninstall.sh                 remove everything (including settings)
#   ./uninstall.sh --keep-config   keep settings and history log
#   ./uninstall.sh --dry-run       only show what would be removed
set -euo pipefail
ID=dev.local.CosmicAppletWifiWatch
BIN="$HOME/.local/bin/cosmic-applet-wifi-watch"
WINGS="$HOME/.config/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings"
KEEP_CONFIG=0; DRY=0
for a in "$@"; do
  case "$a" in
    --keep-config) KEEP_CONFIG=1 ;;
    --dry-run) DRY=1 ;;
    *) echo "unknown option: $a"; exit 1 ;;
  esac
done
run() { if [ $DRY = 1 ]; then echo "would: $*"; else "$@"; fi; }

# 1. Take it out of the panel (the panel then stops the applet).
if [ -f "$WINGS" ] && grep -q "$ID" "$WINGS"; then
  echo "Removing applet from the panel"
  if [ $DRY = 1 ]; then echo "would: edit $WINGS"; else
    sed -i -E "s/\"$ID\", ?//; s/, ?\"$ID\"//; s/\"$ID\"//" "$WINGS"
  fi
fi
run sleep 2
run pkill -f "^$BIN( |\$)" || true

# 2. Remove program, menu entries and login hook.
for f in \
  "$BIN" \
  "$HOME/.local/share/applications/$ID.desktop" \
  "$HOME/.local/share/applications/dev.local.WifiWatchLauncher.desktop" \
  "$HOME/.config/autostart/dev.local.WifiWatchLogin.desktop" \
  "$WINGS.bak-wifi-watch"; do
  [ -e "$f" ] && { echo "Removing $f"; run rm -f "$f"; }
done

# 3. Settings and history log.
STATE="${XDG_STATE_HOME:-$HOME/.local/state}/wifi-watch"
if [ $KEEP_CONFIG = 0 ]; then
  for d in "$HOME/.config/wifi-watch" "$STATE"; do
    [ -d "$d" ] && { echo "Removing $d"; run rm -rf "$d"; }
  done
fi

echo "Done.${DRY:+}"
[ $DRY = 1 ] && echo "(dry run: nothing was changed)"
echo "Source/build folder left in place: $(cd "$(dirname "$0")" && pwd)  (delete it to free ~$(du -sh "$(dirname "$0")/target" 2>/dev/null | cut -f1 || echo 0) of build files)"
