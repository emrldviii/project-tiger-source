# SPDX-License-Identifier: GPL-2.0-or-later
"""The Linux launcher's developer settings take a shadPS4 AppImage (or any program) as the emulator (offline, no Qt needed)."""
import ast
from pathlib import Path
import tempfile
import unittest

LAUNCHER = Path(__file__).resolve().parents[1] / "linux" / "d1-launcher.py"
TEXT = LAUNCHER.read_text(encoding="utf-8")


def function(name):
    node = next(n for n in ast.parse(TEXT).body if isinstance(n, ast.FunctionDef) and n.name == name)
    ns = {"Path": Path}
    exec(compile(ast.Module([node], []), str(LAUNCHER), "exec"), ns)
    return ns[name]


class OwnEmulator(unittest.TestCase):
    def test_an_appimage_path_is_accepted_without_a_shadps4_in_the_folder(self):
        check_emu = function("check_emu")
        with tempfile.TemporaryDirectory() as tmp:
            app = Path(tmp) / "shadPS4.AppImage"
            app.write_bytes(b"x")
            self.assertTrue(check_emu("", str(app)))
            self.assertTrue(check_emu(str(Path(tmp) / "elsewhere"), str(app)))
            self.assertFalse(check_emu(tmp, ""))                       # a folder with only the AppImage is not enough
            self.assertFalse(check_emu("", str(Path(tmp) / "missing.AppImage")))

    def test_the_settings_page_has_a_file_row_for_it_in_the_developer_box(self):
        self.assertIn('path_row(form, "D1_EMU_BIN"', TEXT)
        self.assertIn("QFileDialog.getOpenFileName", TEXT)
        # saved with the other text boxes, and the release keeps clearing it unless the developer switch is on
        self.assertIn('for k in ("D1_SRC", "D1_EMU", "D1_EMU_BIN", "D1_SERVER_BIN"):', TEXT)


if __name__ == "__main__":
    unittest.main()
