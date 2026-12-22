# SPDX-License-Identifier: GPL-2.0-or-later
"""Discord rich presence on Linux and macOS (the Windows launcher's D1_LAUNCHER_DISCORD / D1_DISCORD / D1_DISCORD_STATE), offline.

The two shell functions are extracted from the real scripts and run with a fake activities.tsv; nothing starts an emulator.
"""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_macos_tools import _func, find_bash

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = {"linux": ROOT / "linux" / "d1-linux.sh", "macos": ROOT / "macos" / "d1-mac.sh"}
LAUNCHER = (ROOT / "linux" / "d1-launcher.py").read_text(encoding="utf-8")
BASH = find_bash()
TSV = "# comment\nindex\tkind\tname\tidentifier\tunlock\tlab\n164\tstory\tA Guardian Rises\tact\t-\tx\n166\tstory\tRestoration\tact\t-\tx\r\n"


def knobs(script, env, session="orbit", activity="", tsv=TSV):
    """(D1_DISCORD, D1_DISCORD_STATE) after export_discord_knobs, for a caller whose $session / $activity are these."""
    text = SCRIPTS[script].read_text(encoding="utf-8")
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp)
        (src / "tools" / "launcher").mkdir(parents=True)
        (src / "tools" / "launcher" / "activities.tsv").write_text(tsv, encoding="utf-8", newline="")
        code = (f'set -u\nD1_SRC="{src.as_posix()}"\nsession="{session}"\nactivity="{activity}"\n' + _func(text, "discord_state") + "\n}\n"
                + _func(text, "export_discord_knobs") + "\n}\n"
                + 'export_discord_knobs\nprintf "%s|%s" "${D1_DISCORD-unset}" "${D1_DISCORD_STATE-unset}"\n')
        r = subprocess.run([BASH, "-c", code], capture_output=True, text=True, timeout=30, env={"PATH": "/usr/bin:/bin", **env})
        assert r.returncode == 0, r.stderr
        on, state = r.stdout.split("|", 1)
        return on, state


@unittest.skipUnless(BASH, "needs bash")
class Knobs(unittest.TestCase):
    def test_on_by_default_with_the_state_named_after_the_session(self):
        for script in SCRIPTS:
            for session, state in (("orbit", "In orbit"), ("together", "In orbit"), ("test-together", "In orbit"), ("tower", "The Tower"),
                                   ("mission1", "A Guardian Rises")):
                self.assertEqual(knobs(script, {}, session), ("1", state), (script, session))

    def test_a_picked_activity_is_named_from_activities_tsv_and_a_bad_one_falls_back(self):
        for script in SCRIPTS:
            self.assertEqual(knobs(script, {}, "mission1", "166"), ("1", "Restoration"), script)      # a CRLF row too
            self.assertEqual(knobs(script, {}, "mission1", "999"), ("1", "A Guardian Rises"), script)
            self.assertEqual(knobs(script, {}, "mission1", "x; rm -rf"), ("1", "A Guardian Rises"), script)
            self.assertEqual(knobs(script, {}, "mission1", "166", tsv=""), ("1", "A Guardian Rises"), script)

    def test_the_settings_switch_turns_it_off_and_the_testers_own_values_win(self):
        for script in SCRIPTS:
            self.assertEqual(knobs(script, {"D1_LAUNCHER_DISCORD": "0"})[0], "0", script)
            self.assertEqual(knobs(script, {"D1_LAUNCHER_DISCORD": "0", "D1_DISCORD": "1"})[0], "0", script)   # the switch is the setting
            self.assertEqual(knobs(script, {"D1_DISCORD": "0"})[0], "0", script)                             # an older D1_DISCORD=0 still counts
            self.assertEqual(knobs(script, {"D1_DISCORD_STATE": "Testing"})[1], "Testing", script)
            self.assertEqual(knobs(script, {"D1_LAUNCHER_DISCORD": ""})[0], "1", script)

    def test_a_session_without_a_state_line_sets_none(self):
        for script in SCRIPTS:
            self.assertEqual(knobs(script, {}, "some-profile"), ("1", "unset"), script)


class Wiring(unittest.TestCase):
    def test_both_scripts_export_the_knobs_inside_the_emulators_subshell(self):
        for script, text in ((k, v.read_text(encoding="utf-8")) for k, v in SCRIPTS.items()):
            start = text[text.index("start_emulator" + ("_hosted" if script == "macos" else "") + "() {"):]
            self.assertIn("\n      export_discord_knobs\n", start.split("\n}\n", 1)[0], script)

    def test_the_launcher_has_the_switch_on_by_default(self):
        self.assertIn('self.f["D1_LAUNCHER_DISCORD"] = Switch()', LAUNCHER)
        self.assertIn("Show what I'm playing in Discord", LAUNCHER)
        self.assertEqual(LAUNCHER.count('"D1_PC_LAYOUT", "D1_LAUNCHER_TOWER_NPCS", "D1_LAUNCHER_DISCORD"'), 2)    # load and save: "0" is off, blank is on


if __name__ == "__main__":
    unittest.main()
