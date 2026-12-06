#!/usr/bin/env bash
# Builds the prebuilt release archive attached to GitHub releases:
#   dist/cosmic-applet-wifi-watch-<version>-x86_64-linux.tar.gz (+ .sha256)
# It holds the stripped binary, install.sh (which installs that binary when it
# finds no Cargo.toml, so no Rust is needed), uninstall.sh and packaging/README.txt.
# Run from a clean checkout of the release tag: ./packaging/make-release.sh
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
NAME="cosmic-applet-wifi-watch-$VERSION-$(uname -m)-linux"
if [ -n "$(git status --porcelain)" ]; then
  echo "Warning: the working tree has uncommitted changes" >&2
fi

cargo build --release --locked
rm -rf "dist/$NAME" "dist/$NAME.tar.gz" "dist/$NAME.tar.gz.sha256"
mkdir -p "dist/$NAME"
install -m755 target/release/cosmic-applet-wifi-watch "dist/$NAME/"
strip "dist/$NAME/cosmic-applet-wifi-watch"
install -m755 install.sh uninstall.sh "dist/$NAME/"
sed "s/@VERSION@/$VERSION/" packaging/README.txt > "dist/$NAME/README.txt"
(cd dist && tar -czf "$NAME.tar.gz" "$NAME" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
echo "Built dist/$NAME.tar.gz"
cat "dist/$NAME.tar.gz.sha256"
