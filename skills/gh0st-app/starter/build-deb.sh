#!/bin/sh
# Builds hello-zero_<version>_all.deb in this folder. Needs dpkg-deb
# (Debian, Ubuntu, WSL, or `brew install dpkg` on a Mac).
set -eu
cd "$(dirname "$0")"
pkg=$(sed -n 's/^Package: //p' DEBIAN/control)
ver=$(sed -n 's/^Version: //p' DEBIAN/control)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 0755 "$root"  # mktemp makes it 0700, and the deb's ./ would carry that

install -d "$root/DEBIAN" \
  "$root/usr/share/APPLaunch/applications" \
  "$root/usr/share/APPLaunch/apps/$pkg" \
  "$root/usr/share/APPLaunch/bin" \
  "$root/usr/share/APPLaunch/share/images"
install -m 0644 DEBIAN/control "$root/DEBIAN/control"
install -m 0644 "$pkg.desktop" "$root/usr/share/APPLaunch/applications/$pkg.desktop"
install -m 0644 app.py "$root/usr/share/APPLaunch/apps/$pkg/app.py"
install -m 0644 icon.png "$root/usr/share/APPLaunch/share/images/$pkg.png"
cat > "$root/usr/share/APPLaunch/bin/$pkg" <<SH
#!/bin/sh
exec python3 /usr/share/APPLaunch/apps/$pkg/app.py "\$@"
SH
chmod 0755 "$root/usr/share/APPLaunch/bin/$pkg"

dpkg-deb --root-owner-group --build "$root" "${pkg}_${ver}_all.deb"
