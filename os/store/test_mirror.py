"""Tests for mirror.py. Run: python3 -m unittest discover os/store

The golden files in testdata/ are what the fixture registry turns into.
gh0st-core's store tests parse the same files, so the two sides can't
drift. UPDATE=1 writes them again.
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest

import mirror

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(HERE, "testdata")


def row(sha, pkg, **kw):
    r = {c: "" for c in mirror.CHECKED_COLS}
    r.update(sha256=sha, package=pkg, version="1.0", arch="arm64", facts=mirror.FACTS)
    r.update(kw)
    return r


def fixture():
    with open(os.path.join(DATA, "registry.json"), encoding="utf-8") as f:
        apps = json.load(f)["apps"]
    h = lambda c: c * 64
    checked = {
        h("a"): row(h("a"), "acidzero", version="0.2.0", desktop="acidzero"),
        h("b"): row(h("b"), "netclock"),
        # Its dependencies may not exist: apt says so at install.
        h("c"): row(h("c"), "needsfoo", arch="all"),
        h("d"): row(h("d"), "other"),
        h("f"): row(h("f"), "oldarch", arch="armhf"),
        h("1"): row(h("1"), "badver", version="v1"),
        h("2"): row(h("2"), "twice"),
        h("3"): row(h("3"), "twice"),
    }
    cn = {"acidzero": {"sha256": h("a"),
                       "url": "https://cardputer-zero-repo.oss-cn-shenzhen.aliyuncs.com/packages/pool/main/acidzero/acidzero_0.2.0_arm64.deb"},
          "netclock": {"sha256": h("0"), "url": "https://cardputer-zero-repo.oss-cn-shenzhen.aliyuncs.com/packages/x.deb"}}
    return apps, checked, cn


class Golden(unittest.TestCase):
    def test_the_fixture_makes_the_golden_files(self):
        apps, checked, cn = fixture()
        dropped = mirror.screen(apps)
        lines, kept = mirror.listing(apps, checked, cn, dropped)
        shots = {}
        for a in kept:
            for i, u in enumerate(a["screenshots"]):
                shots[u] = {"url": u, "etag": "", "sha256": str(i) * 64, "ok": "1"}
        about = "".join(sorted(mirror.about_line(a, shots) for a in kept))
        pin = (mirror.hashlib.sha256(about.encode()).hexdigest(), len(about.encode()))
        catalog = mirror.catalog_text(1763870000, 1766462000, pin, ("1" * 64, 20), sorted(lines))
        out = {"catalog": catalog, "about": about,
               "dropped": "".join(f"{p}\t{w}\n" for p, w in sorted(dropped.items()))}
        for name, text in out.items():
            path = os.path.join(DATA, name)
            if os.environ.get("UPDATE"):
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text)
            with open(path, encoding="utf-8") as f:
                self.assertEqual(f.read(), text, name)


class Listing(unittest.TestCase):
    def test_every_valid_app_is_listed(self):
        apps, checked, cn = fixture()
        lines, _ = mirror.listing(apps, checked, cn, mirror.screen(apps))
        self.assertEqual(sorted(l.split("\t")[1] for l in lines), ["acidzero", "needsfoo", "netclock"])

    def test_only_invalid_entries_are_dropped(self):
        apps, checked, cn = fixture()
        dropped = mirror.screen(apps)
        mirror.listing(apps, checked, cn, dropped)
        self.assertEqual(dropped, {
            "renamed": "the deb is other",
            "evil": "deb URL not on M5's GitHub release",
            "oldarch": "architecture armhf",
            "badver": "bad version",
            "twice": "listed twice",
        })

    def test_a_line_is_app_and_14_fields_with_m5s_words_only(self):
        apps, checked, cn = fixture()
        for a in apps:
            pkg = a["download"]["package"]
            if pkg not in ("acidzero", "netclock"):
                continue
            line, why = mirror.app_line(a, checked[a["download"]["sha256"]], cn.get(pkg))
            f = line.rstrip("\n").split("\t")
            self.assertEqual((f[0], len(f)), ("app", 15), why)
            self.assertEqual(f[6], {"acidzero": "hardware", "netclock": "service,network"}[pkg])

    def test_the_catalog_takes_the_debs_version(self):
        apps, checked, cn = fixture()
        a = apps[0]
        line, _ = mirror.app_line(a, dict(checked["a" * 64], version="0.2.1"), cn["acidzero"])
        self.assertEqual(line.split("\t")[2], "0.2.1")


class Text(unittest.TestCase):
    def test_clean_drops_control_characters_and_caps(self):
        self.assertEqual(mirror.clean("a\tb\r\nc\x1b[31m d", 40), "a b c [31m d")
        self.assertEqual(mirror.clean("abcdef", 4), "abc…")

    def test_plain_keeps_paragraphs_and_drops_markdown(self):
        s = mirror.plain("**Bold** [link](https://x)\r\n\r\n## Head\nline\\nmore")
        # Paragraphs join with a backslash-n; a literal one loses its slash.
        self.assertEqual(s, "Bold link\\nHead linenmore")

    def test_urls_must_be_https_on_known_hosts(self):
        self.assertTrue(mirror.url_ok("https://github.com/CardputerZero/packages/releases/download/a/b.deb", mirror.DEB_HOSTS))
        for bad in ["http://github.com/CardputerZero/packages/releases/download/a.deb",
                    "https://github.com/someone/packages/releases/download/a.deb",
                    "https://github.com/CardputerZero/packages/releases/download/a b.deb",
                    None]:
            self.assertFalse(mirror.url_ok(bad, mirror.DEB_HOSTS), bad)


    def test_english_comes_from_the_en_locale_when_the_top_is_cjk(self):
        app = {"summary": "\u6d77\u6218", "title": "Battleship",
               "locales": {"en": {"summary": "Naval combat"}}}
        self.assertEqual(mirror.english(app, "summary"), "Naval combat")
        self.assertEqual(mirror.english(app, "title"), "Battleship")
        self.assertEqual(mirror.english({"summary": "\u6d77"}, "summary"), "\u6d77")


class Icons(unittest.TestCase):
    def test_a_pack_reads_back(self):
        icons = {"b": b"\x89PNG two", "a": b"\x89PNG one"}
        pack = mirror.build_pack(icons)
        self.assertTrue(pack.startswith(b"gh0st-icons 1\na 0 8\nb 8 8\n\n"))
        self.assertEqual(mirror.read_pack(pack), icons)
        self.assertEqual(mirror.read_pack(b"junk"), {})


@unittest.skipUnless(shutil.which("dpkg-deb"), "needs dpkg-deb")
class Debs(unittest.TestCase):
    def test_facts_are_the_debs_identity_and_its_desktop_file(self):
        with tempfile.TemporaryDirectory() as d:
            root = os.path.join(d, "root")
            for p in ["DEBIAN", "usr/bin", "usr/share/APPLaunch/applications"]:
                os.makedirs(os.path.join(root, p))
            with open(os.path.join(root, "DEBIAN/control"), "w") as f:
                f.write("Package: demo\nVersion: 1.2-1\nArchitecture: arm64\nMaintainer: x <x@example.invalid>\n"
                        "Depends: libc6\nDescription: demo\n")
            for p in ["usr/bin/demo", "usr/share/APPLaunch/applications/demo.desktop"]:
                open(os.path.join(root, p), "w").close()
            deb = os.path.join(d, "demo.deb")
            subprocess.run(["dpkg-deb", "--root-owner-group", "-b", root, deb],
                           check=True, capture_output=True)
            self.assertEqual(mirror.facts(deb, "0" * 64), {
                "sha256": "0" * 64, "package": "demo", "version": "1.2-1", "arch": "arm64",
                "desktop": "demo", "facts": mirror.FACTS,
            })


if __name__ == "__main__":
    unittest.main()
