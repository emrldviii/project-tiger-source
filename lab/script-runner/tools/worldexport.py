#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""The content export of whole worlds in one go, checked: what the script runner needs to place squads and give them
their orders (bundlexport.py, squadcells.py and squadorders.py, in that order).

    worldexport.py ORACLE EBOOT OUT PKGDIR[:PKGDIR...] WORLD [WORLD ...]

PKGDIRs: the game's packages folders, a later one's file wins (the base game, then its update). They are joined in a
folder of links for the oracle, which reads one folder. The squads the project's scripts name in these worlds are then
looked up in the export: one without its row, its cells or its objective's tasks is named, and it is a failure when none
has a row and an objective. OUT/export.txt is written last; a run that finds it with the same first line does nothing. GAME DATA: OUT must be outside any repository; nothing here is ever committed."""
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from d1script.runtime import Runtime  # noqa: E402

REPO = HERE.parents[2]
SCRIPTS = REPO / 'ps4' / 'scripts' / '56578'
FIXTURES = REPO / 'ps4' / 'fixtures' / '56578'
STEPS = ('bundlexport.py', 'squadcells.py', 'squadorders.py')


def stamp(eboot, worlds):
    """What the export depends on: these tools, the scripts and tables they are for, the game program."""
    h = hashlib.sha256()
    for p in [HERE / s for s in STEPS] + [Path(__file__), FIXTURES / 'worlds' / 'slice-sets.tsv', FIXTURES / 'scripts' / 'slice-states.tsv'] \
            + sorted(p for w in worlds for p in (SCRIPTS / w).rglob('*.es*') if p.is_file()):
        h.update(p.read_bytes())
    h.update(str(os.path.getsize(eboot)).encode())
    return f'{h.hexdigest()} {" ".join(worlds)}'


def check(out, world):
    """(what the export lacks for `world`'s scripts, how many of their squads it can serve)."""
    rt = Runtime()
    export = Path(out) / f'{world}.json'
    rt.handle({'type': 'hello', 'proto': 1, 'build': '56578', 'activity': world, 'bundles_path': str(export), 'tick_hz': 10}, [str(SCRIPTS / world)])
    if rt.stub:
        return [f'{world}: no script starts it'], 0
    rt.start()
    bad = [f'{world}: no row for {name} ({bundle:#010x})' for (bundle, name), n in rt.by_name.items() if n.row is None]
    good = 0
    for n in [n for k, n in rt.natives.items() if k[1] == 1]:
        obj = getattr(n, 'objective', None)
        lacks = []
        if not obj:
            lacks.append('objective')
        elif not any(o['typeIndex'] == obj['typeIndex'] and o['tasks'] for o in rt.orders.get(str(n.bundle), [])):
            lacks.append('tasks of its objective')
        good += 'objective' not in lacks       # without tasks or cells it is still placed: where it stands, as one cell
        if not rt.squad_cells.get(f'{n.bundle:#010x}:{n.name}'):
            lacks.append('cells')
        bad += [f'{world}: no {what} for {n.name} ({n.bundle:#010x})' for what in lacks]
    return bad, good


def main(argv):
    if len(argv) < 5:
        print(re.search(r'worldexport\.py ORACLE.*', __doc__)[0], file=sys.stderr)
        return 2
    oracle, eboot, out, pkgdirs, worlds = argv[0], argv[1], Path(argv[2]).resolve(), argv[3].split(os.pathsep), argv[4:]
    if out == REPO or REPO in out.parents:
        print(f'{out} is inside the repository: the export is game data', file=sys.stderr)
        return 2
    done, want = out / 'export.txt', stamp(eboot, worlds)
    if done.is_file() and done.read_text(encoding='utf-8').splitlines()[:1] == [want]:
        print(f'the content export in {out} is up to date')
        return 0
    out.mkdir(parents=True, exist_ok=True)
    done.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as links:
        files = {p.name: p.resolve() for d in pkgdirs for p in sorted(Path(d).glob('*.pkg'))}
        if not files:
            print(f'no .pkg files in {argv[3]}', file=sys.stderr)
            return 1
        for name, path in files.items():
            os.symlink(path, Path(links) / name)
        shutil.rmtree(out / '_tags', ignore_errors=True)     # tags of an earlier run, perhaps of another game
        for step in STEPS:
            args = [links, eboot] + ([str(FIXTURES)] if step == 'bundlexport.py' else []) + [str(out)]
            print(f'{step}...', flush=True)
            r = subprocess.run([sys.executable, str(HERE / step), oracle, *args, *worlds])
            if r.returncode:
                print(f'{step} failed ({r.returncode})', file=sys.stderr)
                return 1
        shutil.rmtree(out / '_tags', ignore_errors=True)
    bad, good, failed = [], 0, []
    for w in worlds:
        b, n = check(out, w)
        bad, good, failed = bad + b, good + n, failed + ([] if n else [w])
    if bad:
        print(f'the content export lacks {len(bad)} things:', *bad[:40], sep='\n  ')
    if failed:
        print(f'no squad can be placed in {", ".join(failed)}')
    if not good:
        return 1
    done.write_text('\n'.join([want, f'{good} squads', *bad]) + '\n', encoding='utf-8')
    print(f'content export: {good} squads in {len(worlds)} worlds -> {out}')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
