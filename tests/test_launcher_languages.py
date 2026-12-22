# SPDX-License-Identifier: GPL-2.0-or-later
"""The game languages a copy has data for (linux/d1_ui_bridge.py package_languages), read from package headers (offline, synthetic files)."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "linux"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import d1_ui_bridge as B  # noqa: E402
from test_launcher_live_updates import load  # noqa: E402


def pkg(folder: Path, name: str, locale: int, size: int = 0x140):
    head = bytearray(size)
    head[0x22:0x24] = locale.to_bytes(2, "little")
    (folder / name).write_bytes(bytes(head))


class PackageLanguages(unittest.TestCase):
    def test_the_locale_of_each_package_maps_to_the_launchers_language_ids(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            for n, loc in enumerate((0, 1, 2, 3, 4, 5, 6, 7)):
                pkg(d, f"p{n}.pkg", loc)
            self.assertEqual(B.package_languages([d]), [0, 1, 2, 3, 4, 5, 17])      # the launcher bridge order: the ids ascending
            self.assertEqual(sorted(B.PACKAGE_LOCALES.values()), sorted(B.LANGUAGES))

    def test_only_the_languages_present_and_the_update_folder_counts_too(self):
        with tempfile.TemporaryDirectory() as tmp:
            base, upd = Path(tmp) / "g", Path(tmp) / "u"
            base.mkdir(); upd.mkdir()
            pkg(base, "a.pkg", 0); pkg(base, "a_en.pkg", 1); pkg(base, "a_de.pkg", 4)
            pkg(upd, "b_pt.PKG", 7)
            self.assertEqual(B.package_languages([base, upd]), [1, 4, 17])
            self.assertEqual(B.package_languages([base]), [1, 4])

    def test_unknown_when_nothing_can_be_read(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            self.assertIsNone(B.package_languages([d / "missing"]))
            self.assertIsNone(B.package_languages([d]))
            (d / "short.pkg").write_bytes(b"\x00" * 10)            # too short for a header: skipped
            (d / "note.txt").write_text("x")
            self.assertIsNone(B.package_languages([d]))
            pkg(d, "neutral.pkg", 0)
            self.assertEqual(B.package_languages([d]), [])         # read, but none is a language package
            pkg(d, "odd.pkg", 99)                                   # a locale the game never shipped is ignored
            self.assertEqual(B.package_languages([d]), [])

    def test_only_two_bytes_of_each_file_matter_and_a_directory_named_pkg_is_skipped(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / "dir.pkg").mkdir()
            pkg(d, "big.pkg", 2, size=0x2000)
            self.assertEqual(B.package_languages([d]), [2])


class LauncherWiring(unittest.TestCase):
    def test_the_game_and_the_default_update_folder_are_read_and_the_answer_follows_the_folders(self):
        L = load()
        with tempfile.TemporaryDirectory() as tmp:
            game, upd = Path(tmp) / "CUSA00219-app", Path(tmp) / "CUSA00219-app-UPDATE"
            (game / "packages").mkdir(parents=True); (upd / "packages").mkdir(parents=True)
            self.assertIsNone(L.game_languages({}))                                   # no game folder yet: unknown
            self.assertIsNone(L.game_languages({"D1_GAME": str(game)}))               # no package read yet
            pkg(game / "packages", "a_fr.pkg", 2)
            self.assertEqual(L.game_languages({"D1_GAME": str(game)}), [2])
            pkg(upd / "packages", "b_it.pkg", 3)                                       # D1_UPDATE blank: <game>-UPDATE, and the cache sees the change
            self.assertEqual(L.game_languages({"D1_GAME": str(game)}), [2, 5])
            self.assertEqual(L.game_languages({"D1_GAME": str(game), "D1_UPDATE": str(Path(tmp) / "none")}), [2])


class InfoMessage(unittest.TestCase):
    def test_languages_are_sent_only_when_known_and_in_the_usual_order(self):
        self.assertNotIn("languages", json.loads(B.info_message())["payload"])
        self.assertEqual(json.loads(B.info_message(languages=[17, 1, 2]))["payload"]["languages"], [1, 2, 17])
        self.assertEqual(json.loads(B.info_message(languages=[1, 99]))["payload"]["languages"], [1])


if __name__ == "__main__":
    unittest.main()
