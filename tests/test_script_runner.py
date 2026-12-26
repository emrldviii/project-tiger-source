# SPDX-License-Identifier: GPL-2.0-or-later
"""lab/script-runner (d1script, the script sidecar without BullShcript): it reads every script in the repository, a
world folder overlays only its own files, and, with a content export (D1_BUNDLES_DIR, game data) and a port of
strike_starfish (D1_DEVILS_LAIR_SCRIPTS), Devil's Lair plays to its end against a simulated game. Nothing here says anything works in game."""
import os
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
RUNNER = REPO / 'lab' / 'script-runner'
sys.path.insert(0, str(RUNNER))
from d1script import lang as L  # noqa: E402
from d1script.interp import Env  # noqa: E402
from d1script.runtime import SCRIPT_EXT, Runtime  # noqa: E402


class ScriptRunnerTests(unittest.TestCase):
    def test_a_table_of_nav_points_gives_their_places(self):
        sys.path.insert(0, str(RUNNER / 'tools'))
        from navpoints import places
        import struct
        points = [(0x1111, 44, 7, (1.5, -2.25, 3.0)), (0x1111, 44, 9, (10.5, -20.25, 30.75))]
        d = bytearray(0x220) + struct.pack('<QQQQQ', 0, 2, 0x20, 2, 0x60)
        d = d.ljust(0x260, b'\0') + b''.join(struct.pack('<QIHhiI', 0, bundle, kind, index, 21, 0) for bundle, kind, index, _ in points)
        d = d.ljust(0x2B0, b'\0') + b''.join(struct.pack('<II8x4f4f', 0xAB, index, 0, 0, 0, 1, *at, 1) for _, _, index, at in points)
        self.assertEqual(places(bytes(d)), {(0x1111, 7): [1.5, -2.25, 3.0], (0x1111, 9): [10.5, -20.25, 30.75]})
        self.assertEqual(places(bytes(d[:-1])), {}, 'cut short')
        self.assertEqual(places(b''), {})

    def test_a_chests_definition_gives_the_places_it_can_stand_at(self):
        sys.path.insert(0, str(RUNNER / 'tools'))
        from lootplaces import kind_of, places
        import struct
        d = bytearray(0x4A0)
        struct.pack_into('<IBxh', d, 0x458, 0x1111, 4, 3)
        struct.pack_into('<QQ', d, 0x480, 2, 0x10)  # the list starts 0x10 further on than it says it is
        d = d.ljust(0x4A8, b'\0') + b''.join(struct.pack('<I28x4f3f4x', 0xAB, 0, 0, 0, 1, *at).ljust(0x90, b'\0') for at in ((1.5, -2.25, 3.0), (10.5, -20.25, 30.75)))
        self.assertEqual(places(bytes(d)), (0x1111, 3, [[1.5, -2.25, 3.0], [10.5, -20.25, 30.75]]))
        self.assertIsNone(places(bytes(d[:-1])), 'cut short')
        self.assertIsNone(places(b''))
        d[0x45C] = 1
        self.assertIsNone(places(bytes(d)), 'not an object')
        self.assertEqual([kind_of(n) for n in ('chest_mc_2', 'thorium_a', 'door_1', '', None)], ['chest', 'node', None, None, None])

    def test_every_script_in_the_repository_parses(self):
        files = [p for p in sorted((REPO / 'ps4' / 'scripts' / '56578').rglob('*')) if p.suffix in SCRIPT_EXT and p.is_file()]
        self.assertGreater(len(files), 1000, 'the project scripts')
        bad = []
        for p in files:
            try:
                L.parse(p.read_text(encoding='utf-8', errors='replace'), str(p))
            except L.ParseError as e:
                bad.append(f'{p.relative_to(REPO)}: {e}')
        self.assertEqual(bad, [])

    def test_a_declared_command_script_gives_its_orders(self):
        mod = L.parse('''@member_counts([{0x19C57E66: 2, 0x19C57E65: 1}, {}])
squad sq_a
command_script cs_go(times):
    for i in range(0, times):
        sleep(1 + i)
    scripted_sequence("wave")
    ability("teleport", "command_script")
def go():
    return cs_go(2)
''', 'made up')
        self.assertEqual((mod.funcs['cs_go'].kind, [d.name for d in mod.decls]), ('command_script', ['sq_a']))
        said = []
        rt = Runtime(said.append, lambda line: None)
        env = Env(rt.instantiate(L.Module('made up', funcs=mod.funcs), '', 1, ''), {}, 'test')
        counts = rt.run_sync(rt.interp.ev(mod.decorators[0][1][0], env))
        self.assertEqual(counts, [{0x19C57E66: 2, 0x19C57E65: 1}, {}])
        orders = rt.run_sync(rt.interp.ev(L.Call(1, L.Name(1, 'go')), env))
        self.assertEqual([(a['atom'], a.get('seconds')) for a in orders.atoms], [('sleep', 1.0), ('sleep', 2.0), ('scripted_sequence', None)])
        self.assertEqual([m['missing'] for m in said if 'missing' in m], ['command_script.ability'], 'an order the runner has no atom for is said, not lost')

    def test_a_world_folder_overlays_only_its_own_files(self):
        with tempfile.TemporaryDirectory() as t:
            base, over = Path(t) / 'base', Path(t) / 'over' / 'w'
            for d, names in ((base / 'w' / 'es' / 'w', ('a.es', 'b.es')), (over / 'es' / 'w', ('b.es',))):
                d.mkdir(parents=True)
                for n in names:
                    (d / n).write_text('# empty\n', encoding='utf-8')
            rt = Runtime(lambda m: None, lambda line: None)
            rt.load([str(over), str(base)], 'w', None)
            loaded = sorted(Path(m.path).relative_to(t).as_posix() for m in rt.all_mods)
        self.assertEqual(loaded, ['base/w/es/w/a.es', 'over/w/es/w/b.es'])

    def test_only_a_patrols_scripts_have_their_user_import_run(self):
        for activity, bound in (('patrol_x', True), ('mission_x', False)):
            with tempfile.TemporaryDirectory() as t:
                (Path(t) / activity / 'es' / activity).mkdir(parents=True)
                (Path(t) / activity / 'es' / activity / f'{activity}.es').write_text(
                    f'@activity("{activity}")\n\n'
                    'bool bound = false\ndef user_import():\n    bound = true\n', encoding='utf-8')
                rt = Runtime(lambda m: None, lambda line: None)
                rt.handle({'type': 'hello', 'proto': 1, 'build': '56578', 'activity': activity, 'tick_hz': 10}, [str(Path(t) / activity)])
                rt.handle({'type': 'start'}, [])
                self.assertEqual(rt.root.fields['bound'], bound, activity)

    def test_devils_lair_plays_to_its_end_against_a_simulated_game(self):
        bundles = os.environ.get('D1_BUNDLES_DIR')
        port = os.environ.get('D1_DEVILS_LAIR_SCRIPTS')
        export = Path(bundles) / 'cosmo_portal_1.json' if bundles else None
        if export is None or not export.is_file() or not port or not Path(port).is_dir():
            self.skipTest('needs D1_BUNDLES_DIR with cosmo_portal_1.json (a content export made from your own game files) '
                          'and D1_DEVILS_LAIR_SCRIPTS (the strike_starfish port made with port.py, kept outside the repository)')
        import simgame
        rt, events, _ = simgame.run([port], 'cosmo_portal_1', str(export))
        phases = [e[2] for e in events if e[1] == 'phase']
        self.assertIn('phase07', ' '.join(map(str, phases)), phases)
        self.assertIn('activity_complete', [e[1] for e in events])
        self.assertTrue(any(e[1] == 'dropped' for e in events), 'the Walker is dropped from its skiff')


if __name__ == '__main__':
    unittest.main()
