#!/bin/sh
# Builds hello-zero_<version>_arm64.deb in this folder, with the SDK
# inside: the gh0st_app package and libgh0st_app.so.1 from the SDK kit.
# Needs dpkg-deb (Debian, Ubuntu, WSL, or `brew install dpkg` on a Mac).
#
#   GH0ST_SDK=path/to/gh0st-app-sdk-1-arm64 ./build-deb.sh
set -eu
cd "$(dirname "$0")"
kit=${GH0ST_SDK:?set GH0ST_SDK to the unpacked gh0st-app-sdk-1-arm64 kit}
[ -f "$kit/lib/libgh0st_app.so.1" ] || { echo "no arm64 library in $kit" >&2; exit 1; }
pkg=$(sed -n 's/^Package: //p' DEBIAN/control)
ver=$(sed -n 's/^Version: //p' DEBIAN/control)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 0755 "$root"  # mktemp makes it 0700, and the deb's ./ would carry that

app=$root/usr/share/APPLaunch/apps/$pkg
install -d "$root/DEBIAN" \
  "$root/usr/share/APPLaunch/applications" \
  "$app/vendor/gh0st_app" \
  "$root/usr/share/APPLaunch/bin" \
  "$root/usr/share/APPLaunch/share/images"
install -m 0644 DEBIAN/control "$root/DEBIAN/control"
install -m 0644 "$pkg.desktop" "$root/usr/share/APPLaunch/applications/$pkg.desktop"
install -m 0644 app.py "$app/app.py"
install -m 0644 "$kit"/python/gh0st_app/*.py "$kit/python/gh0st_app/py.typed" "$app/vendor/gh0st_app/"
# Beside the package, where gh0st_app looks first.
install -m 0644 "$kit/lib/libgh0st_app.so.1" "$app/vendor/gh0st_app/libgh0st_app.so.1"
install -m 0644 icon.png "$root/usr/share/APPLaunch/share/images/$pkg.png"
cat > "$root/usr/share/APPLaunch/bin/$pkg" <<SH
#!/bin/sh
exec python3 /usr/share/APPLaunch/apps/$pkg/app.py "\$@"
SH
chmod 0755 "$root/usr/share/APPLaunch/bin/$pkg"

dpkg-deb --root-owner-group --build "$root" "${pkg}_${ver}_arm64.deb"
