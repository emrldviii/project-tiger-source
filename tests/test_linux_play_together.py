# SPDX-License-Identifier: GPL-2.0-or-later
"""Play together (beta) in the Linux launcher: `d1-linux.sh hosted together` and the launcher's setting (offline).

The relay's `peer` line is read by the extracted shell function against files in a temporary folder; the launcher's
choice of session is the extracted Python function. Nothing starts a relay, an emulator or a server.
"""
import ast
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_macos_tools import _func, find_bash

REPO = Path(__file__).resolve().parents[1]
LINUX_SH = REPO / "linux" / "d1-linux.sh"
LAUNCHER = REPO / "linux" / "d1-launcher.py"
BASH = find_bash()


def peer(lines, name="relay.log"):
    """What relay_peer_now prints for a run folder whose relay log holds these lines."""
    with tempfile.TemporaryDirectory() as tmp:
        run = Path(tmp)
        (run / name).write_bytes(lines.encode())
        script = _func(LINUX_SH.read_text(encoding="utf-8"), "relay_peer_now") + "\n}\n" + f'relay_peer_now "{run.as_posix()}"\n'
        r = subprocess.run([BASH, "-c", script], capture_output=True, text=True, timeout=30)
        assert r.returncode == 0, r.stderr
        return r.stdout.strip()


@unittest.skipUnless(BASH, "needs bash")
class PeerLine(unittest.TestCase):
    def test_the_relays_address_and_name_are_read(self):
        self.assertEqual(peer("d1-relay: peer address=10.78.0.1 player=Emerald_9\nd1-relay: ready session=s-1 slot=1\n"), "10.78.0.1 Emerald_9")

    def test_every_number_of_the_set_is_accepted_and_no_other(self):
        for n in range(1, 13):
            self.assertEqual(peer(f"d1-relay: peer address=10.78.0.{n} player=abc\n"), f"10.78.0.{n} abc")
        for bad in ("0", "13", "01", "100", "255"):
            self.assertEqual(peer(f"d1-relay: peer address=10.78.0.{bad} player=abc\n"), "", bad)

    def test_the_line_is_read_from_either_log_and_with_a_windows_line_end(self):
        self.assertEqual(peer("d1-relay: peer address=10.78.0.2 player=Guardian-2\r\n", "relay.err.log"), "10.78.0.2 Guardian-2")

    def test_a_missing_or_malformed_line_is_nothing(self):
        for text in ("", "d1-relay: ready session=s-1 slot=1\n",
                     "d1-relay: peer address=10.78.0.1\n",
                     "d1-relay: peer address=10.77.0.1 player=abc\n",
                     "d1-relay: peer address=127.78.0.2 player=abc\n",
                     "d1-relay: peer address=10.78.0.1 player=\n",
                     "d1-relay: peer address=10.78.0.1 player=seventeen_chars_xx\n",
                     "d1-relay: peer address=10.78.0.1 player=bad name\n",
                     "d1-relay: peer address=10.78.0.1 player=a;b\n",
                     "d1-relay: peer address=10.78.0.1 player=abc extra\n"):
            self.assertEqual(peer(text), "", text)


class HostedTogether(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.sh = LINUX_SH.read_text(encoding="utf-8")
        cls.hosted = cls.sh[cls.sh.index("\ncmd_hosted() {"):]

    def test_together_is_a_hosted_session_with_the_relays_own_session_name(self):
        self.assertIn("orbit|mission1|tower|together) ;;", self.hosted)
        self.assertIn('--session "$session"', self.hosted)
        self.assertIn("d1-linux.sh hosted [orbit|mission1 [ACTIVITY]|tower|together]", self.sh)

    def test_an_ambient_address_never_reaches_the_emulator(self):
        self.assertIn("D1_RELAY_KEY D1_SERVERS D1_NET_SELF", self.hosted)
        # set from the relay's line only, and only for together
        self.assertEqual(self.hosted.count("D1_NET_SELF="), 1)
        block = self.hosted[self.hosted.index('if [[ "$session" == together ]]; then'):]
        self.assertIn('export D1_NET_SELF="${peer%% *}" D1_PLAYER_NAME="${peer#* }"', block.split("fi\n", 1)[0])

    def test_no_peer_line_or_an_unknown_session_stops_the_start_with_the_plain_message(self):
        self.assertIn("Our servers can't do Play together yet. Turn it off in Settings to play on your own.", self.sh)
        self.assertIn('[[ -n "$peer" ]] || die "$TOGETHER_UNSUPPORTED"', self.hosted)
        self.assertIn('*"refused: unknown session"*) [[ "$session" != together ]] || die "$TOGETHER_UNSUPPORTED"', self.hosted)

    def test_the_address_is_not_printed(self):
        for line in self.hosted.splitlines():
            if "peer" in line and ("say " in line or "echo " in line):
                self.fail(line)


def launcher_function(name):
    tree = ast.parse(LAUNCHER.read_text(encoding="utf-8"))
    node = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == name)
    ns = {}
    exec(compile(ast.Module([node], []), str(LAUNCHER), "exec"), ns)
    return ns[name]


class LauncherSetting(unittest.TestCase):
    def test_the_setting_turns_an_orbit_start_on_our_servers_into_together(self):
        play = launcher_function("play_session")
        on = {"D1_LAUNCHER_PLAY_TOGETHER": "1"}
        self.assertEqual(play("orbit", True, on), "together")

    def test_everything_else_is_unchanged(self):
        play = launcher_function("play_session")
        on = {"D1_LAUNCHER_PLAY_TOGETHER": "1"}
        for session in ("mission1", "tower"):
            self.assertEqual(play(session, True, on), session)
        for env in ({}, {"D1_LAUNCHER_PLAY_TOGETHER": ""}, {"D1_LAUNCHER_PLAY_TOGETHER": "0"}):
            self.assertEqual(play("orbit", True, env), "orbit")
        self.assertEqual(play("orbit", False, on), "orbit")    # This PC has no shared set

    def test_the_launcher_offers_it_on_our_servers_only_and_explains_a_refusal(self):
        text = LAUNCHER.read_text(encoding="utf-8")
        self.assertIn('self.f["D1_LAUNCHER_PLAY_TOGETHER"] = Switch()', text)
        self.assertIn("self.together_row.setVisible(not local)", text)
        self.assertIn("can't do Play together yet", text)


if __name__ == "__main__":
    unittest.main()
