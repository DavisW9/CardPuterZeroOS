#!/bin/sh
# Builds hello-zero_<version>_arm64.deb in this folder from the binary
# `make` built for the device. Needs dpkg-deb (Debian, Ubuntu, WSL, or
# `brew install dpkg` on a Mac).
set -eu
cd "$(dirname "$0")"
pkg=$(sed -n 's/^Package: //p' DEBIAN/control)
ver=$(sed -n 's/^Version: //p' DEBIAN/control)
[ -x "$pkg" ] || { echo "build $pkg first: make GH0ST_SDK=..." >&2; exit 1; }
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 0755 "$root"  # mktemp makes it 0700, and the deb's ./ would carry that

install -d "$root/DEBIAN" \
  "$root/usr/share/APPLaunch/applications" \
  "$root/usr/share/APPLaunch/bin" \
  "$root/usr/share/APPLaunch/share/images"
install -m 0644 DEBIAN/control "$root/DEBIAN/control"
install -m 0644 "$pkg.desktop" "$root/usr/share/APPLaunch/applications/$pkg.desktop"
install -m 0755 "$pkg" "$root/usr/share/APPLaunch/bin/$pkg"
install -m 0644 icon.png "$root/usr/share/APPLaunch/share/images/$pkg.png"

dpkg-deb --root-owner-group --build "$root" "${pkg}_${ver}_arm64.deb"
