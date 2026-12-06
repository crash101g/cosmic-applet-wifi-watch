#!/usr/bin/env bash
# Installs the Wi-Fi Watch COSMIC applet for the current user, and adds it to the top panel.
#  - In a source checkout (Cargo.toml next to this script): builds it first.
#  - In an extracted release archive (prebuilt binary next to this script): installs that binary,
#    no Rust needed.
set -euo pipefail
cd "$(dirname "$0")"
ID=dev.local.CosmicAppletWifiWatch
BIN="$HOME/.local/bin/cosmic-applet-wifi-watch"

if [ -f Cargo.toml ]; then
  # rustup installs to ~/.cargo/bin, which isn't always on PATH (e.g. if ~/.cargo/env isn't sourced).
  if ! command -v cargo >/dev/null 2>&1; then
    if [ -x "$HOME/.cargo/bin/cargo" ]; then
      export PATH="$HOME/.cargo/bin:$PATH"
    else
      echo "Error: cargo not found. Install Rust first: https://rustup.rs" >&2
      exit 1
    fi
  fi
  cargo build --release
  install -Dm755 target/release/cosmic-applet-wifi-watch "$BIN"
elif [ -x ./cosmic-applet-wifi-watch ]; then
  install -Dm755 ./cosmic-applet-wifi-watch "$BIN"
else
  echo "Error: run this from the source folder (to build) or from an extracted release archive" >&2
  echo "(with the prebuilt cosmic-applet-wifi-watch next to install.sh)." >&2
  exit 1
fi

install -Dm644 /dev/stdin "$HOME/.local/share/applications/$ID.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Wi-Fi Watch
Comment=Shows Wi-Fi SSID and IP; blinks red on watched networks
Exec=$BIN
Icon=network-wireless-symbolic
NoDisplay=true
Categories=COSMIC;
X-CosmicApplet=true
X-CosmicHoverPopup=Auto
X-OverflowPriority=10
DESK

# Add to the right side ("wings" end) of the top panel, just before the Network applet.
CFG="$HOME/.config/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings"
DEF=/usr/share/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings
mkdir -p "$(dirname "$CFG")"
[ -f "$CFG" ] || cp "$DEF" "$CFG"
if ! grep -q "$ID" "$CFG"; then
  cp "$CFG" "$CFG.bak-wifi-watch"
  if grep -q '"com.system76.CosmicAppletNetwork"' "$CFG"; then
    sed -i "s/\"com.system76.CosmicAppletNetwork\"/\"$ID\", \"com.system76.CosmicAppletNetwork\"/" "$CFG"
  else
    sed -i "s/\],\[/],[\"$ID\", /" "$CFG"
  fi
fi

echo "Installed. Config: ~/.config/wifi-watch/config.toml"
echo "If it doesn't appear within a few seconds, run: pkill cosmic-panel  (it restarts automatically)"
