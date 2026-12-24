# SPDX-License-Identifier: GPL-2.0-or-later
"""Patrol enemies without BullShcript: lab/script-runner exports a world's content (tools/worldexport.py) and runs the
project's ambient scripts on it. The content here is made up (the shapes the export tools read, with the row names of
the project's own scripts), so this says the pieces fit together, not that anything works in game."""
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

REPO = Path(__file__).resolve().parents[1]
RUNNER = REPO / 'lab' / 'script-runner'
FIXTURES = REPO / 'ps4' / 'fixtures' / '56578'
sys.path.insert(0, str(RUNNER))
from d1script.natives import PlayerMonitor, Squad  # noqa: E402
from d1script.runtime import Runtime  # noqa: E402

WORLD, AREA = 'ambient_cosmo', 0xA2F66E1A      # the Cosmodrome; region 48's bundle: 9 groups, 12 squads
WORLDS = {WORLD: 0x80F00000, 'ambient_hiveship': 0x81F00000}     # the Dreadnaught's tags start with 0x81
ISHTAR_COMMONS = 0x8CC31436     # Venus, region 120: in neither order table
ORACLE = '''import json, os, shutil, sys
for line in sys.stdin:
    a = json.loads(line)['args']
    tag, out = int(a[a.index('--tag') + 1], 16), a[a.index('-o') + 1]
    src = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'tags', f'{tag:08x}')
    if os.path.exists(src) and os.path.exists(os.path.join(os.environ['D1_PKGDIR'], 'w_base_0.pkg')):
        shutil.copy(src, out)
    print('\\x01D1-ORACLE-END', flush=True)
'''


def rows_tsv(path):
    lines = [l.rstrip('\n').split('\t') for l in path.read_text(encoding='utf-8').splitlines() if not l.startswith('#')]
    return [dict(zip(lines[0], l)) for l in lines[1:]]


def make_tags(world, free):
    """Tags of `world`, new ones from `free` on, in the shapes the export tools read: every row its scripts name, at an
    index the world tables give that kind."""
    names = Runtime()
    names.load([str(REPO / 'ps4' / 'scripts' / '56578' / world)], world, None)
    names.start()
    want = {}
    for (bundle, name), row in names.by_name.items():
        kind = 1 if isinstance(row, Squad) else 28 if isinstance(row, PlayerMonitor) else 3 if name.endswith('_objective') else 99
        want.setdefault(bundle, {}).setdefault(kind, []).append(name)
    listed = {}
    for r in rows_tsv(FIXTURES / 'worlds' / 'bundles.tsv'):
        listed.setdefault(int(r['bundle_tag'], 16), (int(r['group'], 16), {}))[1].update(
            {int(c.split(':')[1]): int(c.split(':')[0]) for c in r['clients'].split() if ':' in c})
    tags = {}

    def tag(data):
        at = free + len(tags)
        tags[at] = bytes(data)
        return at

    def wrapper(cls, target):
        w = bytearray(88)
        struct.pack_into('<I', w, 0x0C, target)
        struct.pack_into('<I', w, 0x20, cls)
        return tag(w)

    for r in rows_tsv(FIXTURES / 'worlds' / 'slice-sets.tsv'):
        if r['world'] != world:
            continue
        for t in {int(t, 16) for col in ('global', 'authoritative', 'private') for t in r[col].split(',') if t not in ('-', '')}:
            bundle, kinds = listed.get(t, (t, {}))
            left = {k: list(v) for k, v in want.get(bundle, {}).items()}
            table = []
            for i in range(max(kinds, default=-1) + 1):
                k = kinds.get(i, 98)
                table.append((k, left[k].pop(0) if left.get(k) else f'row_{i}'))
            table += [(k, n) for k, ns in left.items() for n in ns]
            refs = []
            for k, _ in table:
                if k == 1:
                    roster = bytearray(0x28)
                    struct.pack_into('<Q', roster, 0x20, 2)
                    host = bytearray(0x550)
                    struct.pack_into('<I', host, 0x10, 0x811C9DC5)     # the empty name's hash, which looks like a tag
                    struct.pack_into('<I', host, 0x540, tag(roster))
                    refs.append(wrapper(0x808007BC, tag(host)))
                elif k == 3:
                    tasks = struct.pack('<QII', 20, 0x8080050B, 0) + b''.join(struct.pack('<3II24x', 0, 0, 0, n + 1) for n in range(20))
                    refs.append(wrapper(0x80800560, tag(tasks + struct.pack('<QII', 21, 0x80800070, 0) + struct.pack('<21I', *range(21)))))
            head = struct.pack('<8xII8xQQ', 0, bundle, len(table), 0x10 * (len(refs) // 4 + 1))
            head += struct.pack(f'<{len(refs)}I', *refs).ljust(0x10 * (len(refs) // 4 + 1), b'\0')
            first = 0x20 + 0x10 * (len(refs) // 4 + 1) + 0x10
            body, text = b'', b''
            for i, (k, n) in enumerate(table):
                at = first + 0x10 * i
                body += struct.pack('<Qq', k, first + 0x10 * len(table) + len(text) - (at + 8))
                text += n.encode() + b'\0'
            data = bytearray(head.ljust(first, b'\0'))
            struct.pack_into('<I', data, first - 8, 0x808007D3)
            tags[t] = bytes(data) + body + text
    return tags


def make_content(folder):
    (folder / 'tags').mkdir()
    for world, free in WORLDS.items():
        for t, d in make_tags(world, free).items():
            (folder / 'tags' / f'{t:08x}').write_bytes(d)
    (folder / 'oracle').write_text(f'#!{sys.executable}\n{ORACLE}', encoding='utf-8')
    (folder / 'oracle').chmod(0o755)
    (folder / 'eboot').write_bytes(b'made up')
    for d, p in (('base', 'w_base_0.pkg'), ('update', 'w_base_1.pkg')):
        (folder / d).mkdir()
        (folder / d / p).write_bytes(b'')


def export(folder, out):
    return subprocess.run([sys.executable, '-I', str(RUNNER / 'tools' / 'worldexport.py'), str(folder / 'oracle'), str(folder / 'eboot'), str(out),
                           os.pathsep.join([str(folder / 'base'), str(folder / 'update')]), *WORLDS], capture_output=True, text=True, encoding='utf-8')


@unittest.skipIf(os.name == 'nt', 'the made-up oracle is a script with a #! line')
class PatrolEnemies(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.dir = Path(cls.tmp.name)
        make_content(cls.dir)
        cls.out = cls.dir / 'export'
        cls.made = export(cls.dir, cls.out)

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def test_the_export_has_every_squad_and_is_made_once(self):
        self.assertEqual(self.made.returncode, 0, self.made.stdout + self.made.stderr)
        self.assertIn('content export: 170 squads in 2 worlds', self.made.stdout)
        self.assertEqual((self.out / 'export.txt').read_text(encoding='utf-8').splitlines()[1:], ['170 squads'], 'nothing is missing')
        self.assertEqual(sorted(p.name for p in self.out.iterdir()), sorted([f'{w}.{x}' for w in WORLDS for x in ('json', 'squads.json', 'orders.json')] + ['export.txt']))
        self.assertIn('is up to date', export(self.dir, self.out).stdout)

    def test_an_export_that_reads_nothing_fails_and_is_not_kept(self):
        with tempfile.TemporaryDirectory() as t:
            empty = Path(t)
            for name in ('oracle', 'eboot', 'update'):
                (empty / name).symlink_to(self.dir / name)
            (empty / 'base').mkdir()
            r = export(empty, empty / 'export')
            self.assertEqual(r.returncode, 1, r.stdout)
            self.assertIn(f'no squad can be placed in {", ".join(WORLDS)}', r.stdout)
            self.assertFalse((empty / 'export' / 'export.txt').exists())

    def test_an_area_places_its_own_enemies_with_orders_and_again_once_they_are_dead(self):
        env = dict(os.environ, D1_BUNDLES_DIR=str(self.out), D1_SCRIPTS_DIR=str(REPO / 'ps4' / 'scripts' / '56578' / WORLD),
                   D1_SCRIPTS_KNOWN_ORDERS='1', D1_SCRIPTS_NEAREST_ORDERS='1')
        p = subprocess.Popen([sys.executable, str(RUNNER / 'sidecar.py')], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=env)
        self.addCleanup(lambda: (p.stdin.close(), p.stdout.close(), p.wait()))
        now = [0]

        def send(**m):
            p.stdin.write(json.dumps(m) + '\n')
            p.stdin.flush()

        def until(kind):
            got = []
            while True:
                line = p.stdout.readline()
                self.assertTrue(line, 'the runner ended')
                got.append(json.loads(line))
                if got[-1]['type'] == kind:
                    return got

        def run(seconds):
            squads = []
            for _ in range(seconds * 10):
                now[0] += 1
                send(type='tick', now=now[0])
                for m in until('tick_done'):
                    self.assertNotEqual(m['type'], 'error', m)
                    squads += [c for c in m.get('changes', []) if c['kind'] == 'squad' and c['state'].get('placedAt') is not None]
            return squads

        send(type='hello', proto=1, build='56578', activity=WORLD, tick_hz=10)
        self.assertEqual(until('loaded')[-1]['compile_errors'], [])
        send(type='active_bundles', bundles=[AREA])
        send(type='start')
        ready = until('ready')[-1]
        self.assertEqual((ready['script_tags'], ready['unresolved']), ([f'{AREA:#010x}'], []))
        self.assertEqual(run(19), [], 'the groups wait for a player or 20 s')
        first = run(3)
        self.assertEqual({c['item']['bundle'] for c in first}, {AREA}, "another area's enemies are another instance's")
        self.assertEqual(len({c['item']['typeIndex'] for c in first}), 12)
        for c in first:
            self.assertEqual(c['state']['roster'], [1, 1])
            self.assertEqual(c['state']['objective']['bundle'], AREA)
        ordered = [c for c in first if c['state'].get('task') is not None]
        self.assertTrue(ordered)
        for c in ordered:
            self.assertEqual(c['state']['taskInfluencer'], c['state']['task'] + 1, 'as the made-up content says')
        for count in (2, 0):
            for c in first:
                send(type='squad_alive', bundle=AREA, type_index=c['item']['typeIndex'], count=count)
            self.assertEqual(run(1), [])
        self.assertEqual(run(110), [], 'not before they were dead for 120 s')
        again = run(20)
        self.assertEqual({(c['item']['typeIndex'], c['state']['wave']) for c in again}, {(c['item']['typeIndex'], 1) for c in first})

    def test_the_order_tables_name_the_task_and_the_content_its_influencer(self):
        saved = {k: os.environ.get(k) for k in ('D1_SCRIPTS_KNOWN_ORDERS', 'D1_SCRIPTS_NEAREST_ORDERS')}
        self.addCleanup(lambda: [os.environ.pop(k, None) if v is None else os.environ.__setitem__(k, v) for k, v in saved.items()])
        known = next(l.split() for l in (FIXTURES / 'scripts' / 'known-orders.tsv').read_text(encoding='utf-8').splitlines()
                     if l.lower().startswith(f'{AREA:#010x}') and not l.endswith('-1'))
        squad, objective, task = map(int, known[1:4])
        for on, want in (('1', (task, 7, 'known-orders.tsv')), ('', None)):
            os.environ.update(D1_SCRIPTS_KNOWN_ORDERS=on, D1_SCRIPTS_NEAREST_ORDERS='')
            rt = Runtime()
            rt.orders = {str(AREA): [{'typeIndex': objective, 'tasks': [{'influencer': 7}] * (task + 1)}]}
            self.assertEqual(rt.table_task(AREA, squad, objective), want)
            rt.orders[str(ISHTAR_COMMONS)] = [{'typeIndex': 3, 'tasks': [{'influencer': 5}, {'influencer': 6}]}]
            self.assertIsNone(rt.table_task(ISHTAR_COMMONS, 17, 3), 'no stand-in without the second table')
            rt.orders = {}
            self.assertIsNone(rt.table_task(AREA, squad, objective), 'no influencer without the content')

    def test_an_area_in_no_order_table_takes_the_first_task(self):
        with mock.patch.dict(os.environ, D1_SCRIPTS_KNOWN_ORDERS='1', D1_SCRIPTS_NEAREST_ORDERS='1'):
            rt = Runtime()
            tasks = [{'influencer': 5}, {'influencer': 6}]
            rt.orders = {str(b): [{'typeIndex': 3, 'tasks': tasks}, {'typeIndex': 4, 'tasks': []}] for b in (ISHTAR_COMMONS, AREA)}
            self.assertEqual(rt.table_task(ISHTAR_COMMONS, 17, 3)[:2], (0, 5))
            self.assertIsNone(rt.table_task(ISHTAR_COMMONS, 17, 4), 'an objective without tasks')
            self.assertIsNone(rt.table_task(AREA, 999, 3), 'a squad the tables of a listed area leave out holds where it is')
            rt.phases = [('phase01', None)]
            self.assertIsNone(rt.table_task(ISHTAR_COMMONS, 17, 3), 'never in a mission')


if __name__ == '__main__':
    unittest.main()
