# SPDX-License-Identifier: GPL-2.0-or-later
"""Settings > "Run without the emulator" on Linux (D1_LAUNCHER_NATIVE, as on the Windows launcher), offline.

native_prepare is extracted from the real d1-linux.sh and run with a fake native/ folder and a fake `make`; nothing is built or started.
"""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_macos_tools import _func, find_bash

ROOT = Path(__file__).resolve().parents[1]
SH = (ROOT / "linux" / "d1-linux.sh").read_text(encoding="utf-8")
LAUNCHER = (ROOT / "linux" / "d1-launcher.py").read_text(encoding="utf-8")
BASH = find_bash()
FAKE_MAKE = '#!/bin/sh\necho "make $*" >> "$D1_FAKE_LOG"\n[ -z "$D1_FAKE_FAIL" ] || { echo "fatal error: vulkan/vulkan.h: No such file or directory"; exit 2; }\n' \
            'while [ "$1" != "-C" ]; do shift; done; touch "$2/d1native"; chmod +x "$2/d1native"\n'


def prepare(built=False, folder=True, missing="", fail=False):
    """(exit code, stdout, stderr, D1_EMU_BIN, D1_FPS60, the make lines) of native_prepare for a source folder like these."""
    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        (t / "bin").mkdir()
        (t / "bin" / "make").write_text(FAKE_MAKE)
        (t / "bin" / "make").chmod(0o755)
        nd = t / "src" / "native"
        nd.mkdir(parents=True)
        if folder:
            (nd / "Makefile").write_text("all:\n")
            (nd / "d1native-emu.sh").write_text("#!/bin/sh\n")
            (nd / "d1native-emu.sh").chmod(0o755)
        if built:
            (nd / "d1native").write_text("")
            (nd / "d1native").chmod(0o755)
        code = ('set -u\nsay() { printf "%s\\n" "$*"; }\ndie() { printf "d1-linux: %s\\n" "$*" >&2; exit 1; }\n'
                f'has_cmd() {{ [[ " {missing} " != *" $1 "* ]]; }}\n'
                f'D1_SRC="{(t / "src").as_posix()}"\nD1_DATA="{(t / "data").as_posix()}"\nD1_EMU_BIN=""\nD1_FPS60=""\n'
                + _func(SH, "native_prepare") + "\n}\nnative_prepare\nprintf '%s|%s\\n' \"$D1_EMU_BIN\" \"$D1_FPS60\" >&3\n")
        env = {"PATH": f"{t / 'bin'}:/usr/bin:/bin", "D1_FAKE_LOG": str(t / "make.log"), **({"D1_FAKE_FAIL": "1"} if fail else {})}
        out = t / "result.txt"
        r = subprocess.run([BASH, "-c", code.replace(">&3", f'> "{out.as_posix()}"')], capture_output=True, text=True, timeout=30, env=env)
        res = out.read_text().strip().split("|") if out.exists() else ["", ""]
        makes = (t / "make.log").read_text().splitlines() if (t / "make.log").exists() else []
        return r.returncode, r.stdout, r.stderr, res[0].replace(str(t), "<T>"), res[1], [m.replace(str(t), "<T>") for m in makes]


@unittest.skipUnless(BASH, "needs bash")
class NativePrepare(unittest.TestCase):
    def test_builds_then_stands_in_for_the_emulator_with_the_60hz_clock(self):
        rc, out, err, emu, fps, makes = prepare()
        self.assertEqual(rc, 0, err)
        self.assertEqual((emu, fps), ("<T>/src/native/d1native-emu.sh", "1"))
        self.assertEqual(len(makes), 1)
        self.assertRegex(makes[0], r"^make -C <T>/src/native -j\d+ d1native$")
        self.assertIn("d1native stands in for the emulator", out)

    def test_an_already_built_copy_still_goes_through_make_so_changed_sources_rebuild(self):
        rc, _out, err, _emu, fps, makes = prepare(built=True)
        self.assertEqual((rc, fps, len(makes)), (0, "1", 1), err)

    def test_a_failed_build_stops_with_the_output_and_never_falls_back(self):
        rc, _out, err, emu, fps, _makes = prepare(fail=True)
        self.assertEqual(rc, 1)
        self.assertIn("vulkan/vulkan.h", err)
        self.assertIn("building d1native failed", err)
        self.assertIn("vulkan-loader-devel", err)
        self.assertEqual((emu, fps), ("", ""))

    def test_no_native_folder_stops_with_a_message(self):
        rc, _out, err, _emu, _fps, makes = prepare(folder=False)
        self.assertEqual(rc, 1)
        self.assertIn("no native/ folder", err)
        self.assertEqual(makes, [])

    def test_missing_build_tools_are_named_unless_it_is_built(self):
        rc, _out, err, _emu, _fps, makes = prepare(missing="gcc make")
        self.assertEqual(rc, 1)
        self.assertIn("needs gcc make", err)
        self.assertEqual(makes, [])
        rc, _out, err, emu, fps, makes = prepare(built=True, missing="gcc make")     # built already: it runs without the tools
        self.assertEqual((rc, fps, makes), (0, "1", []), err)
        self.assertTrue(emu.endswith("d1native-emu.sh"))


class Wiring(unittest.TestCase):
    def test_only_a_project_servers_start_may_use_it(self):
        hosted = SH[SH.index("\ncmd_hosted() {"):]
        hosted = hosted[:hosted.index("\n}\n")]
        self.assertIn('[[ "${D1_LAUNCHER_NATIVE:-}" != 1 ]] || native_prepare\n    resolve_emu', hosted)
        run = SH[SH.index("\ncmd_run() {"):]
        self.assertNotIn("native_prepare", run[:run.index("\n}\n")])         # This PC always uses the emulator

    def test_the_launcher_offers_it_only_with_a_native_folder_and_treats_it_as_not_contained(self):
        ns = {}
        start = LAUNCHER.index("def native_folder(env):")
        end = LAUNCHER.index("def emu_contained(env):")
        exec("from pathlib import Path\nMAC = False\n" + LAUNCHER[start:end], ns)
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp)
            env = {"D1_SRC": str(src), "D1_LAUNCHER_NATIVE": "1"}
            self.assertIsNone(ns["native_folder"](env))
            self.assertFalse(ns["native_on"](env))
            (src / "native").mkdir()
            (src / "native" / "Makefile").write_text("")
            (src / "native" / "d1native-emu.sh").write_text("")
            self.assertTrue(ns["native_on"](env))
            self.assertFalse(ns["native_on"]({"D1_SRC": str(src)}))
            self.assertFalse(ns["native_on"]({"D1_SRC": str(src), "D1_LAUNCHER_NATIVE": "0"}))
        self.assertIn("    if native_on(env):\n        return (False, False)\n", LAUNCHER)
        self.assertIn('self.f["D1_LAUNCHER_NATIVE"] = Switch()', LAUNCHER)

    def test_macos_has_no_such_switch(self):
        self.assertNotIn("native_prepare", (ROOT / "macos" / "d1-mac.sh").read_text(encoding="utf-8"))
        self.assertIn("if MAC or not src:", LAUNCHER)


if __name__ == "__main__":
    unittest.main()
