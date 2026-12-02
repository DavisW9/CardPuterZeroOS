#!/usr/bin/env bash
# Renders every mockup and prints one hash per PNG, so a refactor that must
# not change a pixel can be checked with diff. The hashes are not kept: the
# lint holds the rules, and a change of look is reviewed from the mockups.
#   scripts/frames-hash.sh > /tmp/before.txt
#   ... change ...
#   scripts/frames-hash.sh > /tmp/after.txt && diff /tmp/before.txt /tmp/after.txt
# It renders twice and leaves out frames that differ between the runs (the
# camera's and media's fakes move with the time), naming them on stderr.
# The design example also rewrites docs/design; git shows if that changed.
# The terminal has no mockups: check it with a --sim session.
set -euo pipefail
cd "$(dirname "$0")/.."

# The top bar's clock, fixed so two runs draw the same frames.
export GH0ST_CLOCK=9:41

render() {
    rm -rf mockups
    cargo run -q -p gh0st-ui --example design >/dev/null 2>&1
    for toml in crates/*/Cargo.toml; do
        grep -q '^name = "mockups"' "$toml" || continue
        crate=$(sed -n 's/^name = "\(gh0st[a-z0-9-]*\)"$/\1/p' "$toml" | head -1)
        cargo run -q -p "$crate" --example mockups >/dev/null 2>&1
    done
    find mockups -name '*.png' -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
render >"$tmp/a"
render >"$tmp/b"
# Lines are "hash  path"; a path may hold spaces.
awk 'NR == FNR { a[substr($0, 67)] = $1; next }
     { p = substr($0, 67)
       if (a[p] == $1) print; else print "unstable: " p > "/dev/stderr" }' \
    "$tmp/a" "$tmp/b"
