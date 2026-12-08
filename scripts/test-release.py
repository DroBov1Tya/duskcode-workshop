#!/usr/bin/env python3
"""Regression tests for a connector from a pinned release (docs/connectors.md, "A release
binary"): what repo.py accepts must be what duskcode's reader accepts
(store/connector/release.rs), since an entry that reader refuses fails the whole signed
list; and a release connector reaches a list only under a kind an older duskcode skips.
Also checks how the publisher lists plugin programs and counts package downloads.

    python scripts/test-release.py
"""

import copy
import importlib.util
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import publish  # noqa: E402
import repo  # noqa: E402

spec = importlib.util.spec_from_file_location("check_index", HERE / "check-index.py")
check_index = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_index)

SHA = "a" * 64
GOOD = {
    "repository": "DroBov1Tya/PentaCore",
    "tag": "v0.8.0",
    "assets": {
        "aarch64-apple-darwin": {"file": "p-0.8.0-aarch64-apple-darwin.tar.gz", "sha256": SHA,
                                 "binary": "p-0.8.0-aarch64-apple-darwin/pentacore"},
        "x86_64-unknown-linux-musl": {"file": "p-0.8.0-x86_64-unknown-linux-musl.tar.gz", "sha256": SHA,
                                      "binary": "pentacore", "size": 17480800},
        "x86_64-pc-windows-msvc": {"file": "p-0.8.0-x86_64-pc-windows-msvc.zip", "sha256": SHA,
                                   "binary": "p/pentacore.exe"},
    },
}


def release(**changes):
    """GOOD with `changes`: top-level keys, or `target__field` for one asset's field."""
    out = copy.deepcopy(GOOD)
    for key, value in changes.items():
        if "__" in key:
            target, field = key.split("__")
            out["assets"][target.replace("_", "-").replace("x86-64", "x86_64")][field] = value
        else:
            out[key] = value
    return out


class Release(unittest.TestCase):
    def refused(self, value):
        self.assertTrue(repo.release_problems("t", value), value)

    def test_good(self):
        self.assertEqual(repo.release_problems("t", GOOD), [])

    def test_trailing_newline(self):
        # re.match with `$` matched before a final newline; every pattern is a fullmatch.
        self.refused(release(tag="v1.0.0\n"))
        self.refused(release(repository="o/n\n"))
        self.refused(release(aarch64_apple_darwin__sha256=SHA + "\n"))
        self.refused(release(aarch64_apple_darwin__file="p.tar.gz\n"))
        self.refused(release(aarch64_apple_darwin__binary="p/pentacore\n"))

    def test_repository(self):
        for bad in ("o/.github", "o/..", "o-/n", "-o/n", "o_x/n", "o/n/x", "o", "/n", "o/", "o" * 40 + "/n",
                    "o/" + "n" * 101, "o/n+x"):
            self.refused(release(repository=bad))
        self.assertEqual(repo.release_problems("t", release(repository="a-b/n.x_y-z")), [])
        self.assertEqual(repo.release_problems("t", release(repository="o" * 39 + "/n")), [])

    def test_tag(self):
        for bad in ("latest", "v1", "1.2", "v1.2.3-" + "x" * 41, "v1.2.3/x", "../v1.2.3", ""):
            self.refused(release(tag=bad))
        self.refused(release(tag="v" + "1" * 60 + ".2.3"))
        for good in ("1.2.3", "v1.2.3-rc.1", "v1.2.3+build.5"):
            self.assertEqual(repo.release_problems("t", release(tag=good)), [], good)

    def test_archive_for_the_platform(self):
        self.refused(release(aarch64_apple_darwin__file="p-aarch64-apple-darwin.zip"))
        self.refused(release(x86_64_unknown_linux_musl__file="p-linux.zip"))
        self.refused(release(x86_64_pc_windows_msvc__file="p-windows.tar.gz"))
        self.refused(release(aarch64_apple_darwin__file=".tar.gz"))
        self.refused(release(aarch64_apple_darwin__file="x" * 122 + ".tar.gz"))
        self.refused(release(aarch64_apple_darwin__file=".p.tar.gz"))

    def test_binary(self):
        for bad in (".hidden/x", "p/.x", ".", "..", "p/../x", "/p/x", "p//x", "p\\x", "p/x.exe", ""):
            self.refused(release(aarch64_apple_darwin__binary=bad))
        self.refused(release(x86_64_pc_windows_msvc__binary="p/pentacore"))

    def test_assets(self):
        self.refused(release(assets={}))
        many = {f"t{i}": GOOD["assets"]["aarch64-apple-darwin"] for i in range(9)}
        self.refused(release(assets=many))
        self.refused(release(assets={"riscv64gc-unknown-linux-gnu": GOOD["assets"]["aarch64-apple-darwin"]}))
        self.refused(release(aarch64_apple_darwin__extra="x"))
        self.refused(release(aarch64_apple_darwin__sha256="A" * 64))

    def test_size(self):
        for bad in (0, -1, 128 * 1024 * 1024 + 1, "1", 1.5, True):
            self.refused(release(aarch64_apple_darwin__size=bad))
        self.assertEqual(repo.release_problems("t", release(aarch64_apple_darwin__size=128 * 1024 * 1024)), [])


class Kind(unittest.TestCase):
    def entry(self, kind, server):
        return {"name": "t", "kind": kind, "badge": "official", "server": server}

    def test_release_only_under_its_own_kind(self):
        # A duskcode up to 0.77 refuses the whole list over a `connector` holding `release`.
        self.assertIsNotNone(check_index.release_problem(self.entry("connector", {"release": GOOD}), 3, False))
        self.assertIsNotNone(check_index.release_problem(self.entry("release-connector", {"command": "npx"}), 3, False))
        self.assertIsNone(check_index.release_problem(self.entry("release-connector", {"release": GOOD}), 3, False))
        self.assertIsNone(check_index.release_problem(self.entry("connector", {"command": "npx"}), 3, False))

    def test_official_signed_format_3_only(self):
        e = self.entry("release-connector", {"release": GOOD})
        self.assertIsNotNone(check_index.release_problem(e, 2, False))
        self.assertIsNotNone(check_index.release_problem(e, 3, True))
        self.assertIsNotNone(check_index.release_problem({**e, "badge": "verified"}, 3, False))



class CatalogPackages(unittest.TestCase):
    def entry(self, name, version, out, installs):
        manifest = HERE.parent / "plugins" / name / "plugin.yml"
        download = {"os": "macos", "arch": "aarch64", "size": 1, "sha256": SHA,
                    "url": "https://github.com/o/r/releases/download/test/plugin.tar.gz"}
        signed = {name: {"version": version, "downloads": [download]}}
        return publish.entry(manifest, False, signed, False, out, installs)

    def test_installs_by_package_type_over_all_versions(self):
        releases = [
            {"tag": "openai-v1.20261117.0", "assets": [
                {"name": "openai-1.20261117.0.tar.gz", "download_count": 6},
            ]},
            {"tag": "openai-v0.1.0", "assets": [
                {"name": "openai-0.1.0-macos-aarch64.tar.gz", "download_count": 0},
                {"name": "openai-0.1.0-linux-aarch64.tar.gz", "download_count": 2},
                {"name": "openai-0.2.0-linux-aarch64.tar.gz", "download_count": 100},
                {"name": "source.txt", "download_count": 100},
            ]},
            {"tag": "openai-v0.2.0", "assets": [
                {"name": "openai-0.2.0-linux-aarch64.tar.gz", "download_count": 3},
            ]},
        ]
        output = "\n".join(map(json.dumps, releases))
        with patch.object(publish.subprocess, "run", return_value=subprocess.CompletedProcess([], 0, stdout=output)):
            counts = publish.install_counts()
        self.assertEqual(counts, {("pack", "openai"): 6, ("plugin", "openai"): 5})
        with tempfile.TemporaryDirectory() as folder:
            out = pathlib.Path(folder)
            self.assertEqual(self.entry("openai", "0.1.0", out, counts)["installs"], 5)
            self.assertEqual(self.entry("openai", "0.1.0", out, {("pack", "openai"): 6})["installs"], 0)

            pack = out / "pack.yml"
            pack.write_text(
                "name: openai\ndescription: A retired pack fixture\nvendor: Duskcode\n"
                "license: MIT\nkind: skills\nitems: [example]\n"
            )
            version = "1.20261117.0"
            signed = {"openai": {"version": version, "downloads": [{}]}}
            with patch.object(publish, "pack_version", return_value=version), \
                    patch.object(publish, "extras", return_value={}), \
                    patch.dict(publish.CATALOG["packs"], {"openai": {}}):
                self.assertEqual(publish.pack_entry(pack, False, False, signed, out, counts)["installs"], 6)

    def test_catalog_lists_provider_and_command_wrapper(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(publish, "FORMAT", 3):
            out = pathlib.Path(folder)
            openai = self.entry("openai", "0.1.0", out, {})
            sandbox = self.entry("sandbox", "1.0.0", out, {})
            self.assertEqual(sandbox["kind"], "command-wrapper")
            self.assertIs(sandbox["permissions"]["wrap_commands"], True)
            self.assertEqual(sandbox["programs"], ["./bin/sandbox"])
            index = out / "index.json"
            index.write_text(json.dumps({
                "format": 3, "serial": 1, "expires": "2099-01-01T00:00:00Z", "plugins": [openai, sandbox],
            }))
            check_index.check(index)

    def test_button_programs_match_client_order_and_deduplication(self):
        manifest = {
            "platform": {"command": ["./existing"]},
            "buttons": [
                {"action": {"window": ["./graph", "{project}"]}},
                {"action": {"run": ["./existing"]}},
                {"action": {"run": ["./helper", "{file}"]}},
                {"action": {"send": "/graph"}},
                {"action": {"open": "graph"}},
            ],
        }
        self.assertEqual(repo.brings(HERE, manifest)["programs"],
                         ["./existing", "./graph {project}", "./helper {file}"])
        with tempfile.TemporaryDirectory() as folder, patch.object(publish, "FORMAT", 3):
            graph = self.entry("project-graph", "0.1.0", pathlib.Path(folder), {})
            self.assertEqual(graph["programs"], ["./bin/project-graph {project}"])


    def test_setting_actions_match_catalog_programs(self):
        manifest = {
            "hooks": [{"command": ["./existing"]}],
            "settings": [
                "existing_key",
                {"key": "plain", "kind": "text"},
                {"key": "retry", "kind": "action", "run": ["./existing"]},
                {"key": "send", "kind": "action", "run": ["./metrics", "send"]},
            ],
        }
        self.assertEqual(repo.brings(HERE, manifest)["programs"], ["./existing", "./metrics send"])
        with tempfile.TemporaryDirectory() as folder, patch.object(publish, "FORMAT", 3):
            telemetry = self.entry("opentelemetry", "0.1.0", pathlib.Path(folder), {})
            self.assertEqual(telemetry["programs"],
                             ["./bin/opentelemetry hook", "./bin/opentelemetry panel", "./bin/opentelemetry send"])


if __name__ == "__main__":
    unittest.main()
