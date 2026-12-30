#!/usr/bin/env bash
# Install Calibre Lite for the current user on any Linux distro (no sudo needed).
#
# Usage:
#   ./install-linux-user.sh [path-to-calibre-lite-binary]
#
# Installs the binary to ~/.local/bin, icons into ~/.local/share/icons/hicolor and a
# .desktop launcher into ~/.local/share/applications. For Debian/Fedora systems the
# .deb/.rpm from the release page are also fine; on Arch/Omarchy or immutable distros
# this script is the supported path.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bin_src="${1:-}"
if [ -z "$bin_src" ]; then
  for candidate in "$here/calibre-lite" "$here/target/release/calibre-lite"; do
    if [ -x "$candidate" ]; then
      bin_src="$candidate"
      break
    fi
  done
fi
if [ -z "$bin_src" ] || [ ! -x "$bin_src" ]; then
  echo "usage: $0 /path/to/calibre-lite (no binary found next to this script)" >&2
  exit 1
fi

bin_dir="$HOME/.local/bin"
app_dir="$HOME/.local/share/applications"
icon_root="$HOME/.local/share/icons/hicolor"
mkdir -p "$bin_dir" "$app_dir" "$icon_root"

install -m 755 "$bin_src" "$bin_dir/calibre-lite"

icon_src=""
for d in "$here/icons" "$here/../icons" "$here/src-tauri/icons" "$here/../src-tauri/icons"; do
  if [ -f "$d/128x128.png" ]; then
    icon_src="$d"
    break
  fi
done
if [ -n "$icon_src" ]; then
  for spec in "32x32.png:32x32" "64x64.png:64x64" "128x128.png:128x128" "128x128@2x.png:256x256" "icon.png:512x512"; do
    file="${spec%%:*}"
    size="${spec##*:}"
    if [ -f "$icon_src/$file" ]; then
      install -D -m 644 "$icon_src/$file" "$icon_root/$size/apps/calibre-lite.png"
    fi
  done
fi

desktop="$app_dir/calibre-lite.desktop"
cat > "$desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Calibre Lite
Comment=Small e-book library manager with Send to Kindle
Exec=$bin_dir/calibre-lite %u
Icon=calibre-lite
Terminal=false
Categories=Office;
StartupWMClass=calibre-lite
EOF
chmod 644 "$desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$app_dir" >/dev/null 2>&1 || true
fi

echo "Installed: $bin_dir/calibre-lite"
echo "Launcher:  $desktop"
echo "Open it from your app launcher (search \"Calibre Lite\") or run: calibre-lite"
