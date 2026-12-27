"""Writes down whose work is inside the Manager and inside PartyUp, with their licenses.

    python tools/licenses.py [--check]

Every Rust package that ends up in the programs, on Windows and on Linux, with its copyright and one copy of
each license text. Writes installer/THIRD-PARTY-RUST.txt and package/THIRD-PARTY-RUST.txt. With --check it
only says whether they're still right, which the test kit does. Cargo gets the packages that aren't on this PC."""
import json, os, re, subprocess, sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TARGETS = {'installer': ['x86_64-pc-windows-gnu', 'x86_64-unknown-linux-gnu'], 'plugin': ['x86_64-pc-windows-gnu']}
OUT = {'installer': REPO / 'installer/THIRD-PARTY-RUST.txt', 'plugin': REPO / 'package/THIRD-PARTY-RUST.txt'}
CARGO = Path.home() / '.cargo/bin/cargo'
# Shorter ones first: with "MIT OR Apache-2.0" the MIT license is the one that's used.
ORDER = ['mit', 'isc', 'zlib', 'bsd', 'boost', 'bsl', 'unlicense', 'license', 'licence', 'copying', 'apache']
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def inside(folder):
    """The packages that end up in a program: no tools that only run while it's being built."""
    found = {}
    for target in TARGETS[folder]:
        r = subprocess.run([str(CARGO), 'metadata', '--format-version', '1', '--locked', '--filter-platform', target, '--manifest-path', str(REPO / folder / 'Cargo.toml')], capture_output=True)
        if r.returncode:
            sys.exit(r.stderr.decode('utf-8', 'replace')[-800:])
        data = json.loads(r.stdout)
        packages = {p['id']: p for p in data['packages']}
        nodes = {n['id']: n for n in data['resolve']['nodes']}
        root = data['resolve']['root']
        todo, seen = [root], {root}
        while todo:
            id = todo.pop()
            for d in nodes[id]['deps']:
                if d['pkg'] in seen or not any(k['kind'] is None for k in d['dep_kinds']):
                    continue
                if any('proc-macro' in t['kind'] for t in packages[d['pkg']]['targets']):
                    continue
                seen.add(d['pkg'])
                todo.append(d['pkg'])
        found |= {(packages[i]['name'], packages[i]['version']): packages[i] for i in seen - {root}}
    return [found[k] for k in sorted(found)]


def texts(package):
    """The license files that count, with their paths."""
    folder = Path(package['manifest_path']).parent
    files = [f for f in folder.iterdir() if f.is_file() and re.match(r'(?i)(licen[sc]e|copying|unlicense|copyright)', f.name)]
    files += [f for d in folder.iterdir() if d.is_dir() and re.match(r'(?i)licen[sc]es?$', d.name) for f in sorted(d.iterdir()) if f.is_file()]
    fonts = sorted((folder / 'fonts').glob('*L.txt')) if (folder / 'fonts').is_dir() else []
    either = ' OR ' in (package['license'] or '') or '/' in (package['license'] or '')
    rank = lambda f: next((i for i, o in enumerate(ORDER) if o in f.name.lower()), 99)
    files = sorted((f for f in files if f.name.upper() != 'COPYRIGHT'), key=lambda f: (rank(f), f.name))
    return (files[:1] if either else files) + fonts


def split(text):
    """The copyright lines, and the license without them."""
    text = text.replace('\r\n', '\n').replace('\ufeff', '')
    mine = [' '.join(l.split()) for l in text.split('\n') if re.match(r'\s*(copyright\b(?! (notice|holder|owner|license|statement))|\(c\)|\u00a9)', l, re.I) and re.search(r'\d{4}|\bthe .+ (authors|developers|contributors)\b|<.+@', l, re.I)]
    if 'Apache License' in text and 'APPENDIX' in text:
        return [m for m in mine if '[yyyy]' not in m], text.strip()
    rest = [l for l in text.split('\n') if ' '.join(l.split()) not in mine]
    return mine, re.sub(r'\n{3,}', '\n\n', '\n'.join(l.rstrip() for l in rest)).strip()


def same(text):
    if 'Apache License' in text and 'Version 2.0' in text and len(text) > 5000:
        return 'apache'  # they only differ in the example at the end
    return re.sub(r'[^a-z]', '', re.sub(r'(?i)^\W*(the )?mit license( \(mit\))?', '', text.strip()).lower())


def page(folder):
    groups, bare = {same(MIT): ('MIT License\n\n' + MIT, [('the Rust standard library', ['Copyright (c) The Rust Project Contributors'])])}, []
    for p in inside(folder):
        name = f'{p["name"]} {p["version"]}'
        files = texts(p)
        if not files:
            # Some packages only name their license.
            who = ', '.join(re.sub(r'\s*<.*?>', '', a) for a in p['authors']) or f'the {p["name"]} authors'
            bare.append((name, p['license'] or '', [f'Copyright (c) {who}']))
        for f in files:
            who, text = split(f.read_text('utf-8', 'replace'))
            groups.setdefault(same(text), (text, []))[1].append((name, who))
    for name, license, who in bare:
        kind = 'apache' if 'MIT' not in license and 'Apache-2.0' in license else same(MIT)
        if kind not in groups or not re.search('MIT|Apache-2.0', license):
            sys.exit(f'{name} has no license file and says {license or "nothing"}')
        groups[kind][1].append((name, who))
    out = ['# Rust packages', '', 'These are part of the program, under the licenses below. Written by tools/licenses.py.']
    for text, users in sorted(groups.values(), key=lambda g: -len(g[1])):
        out += ['', '-' * 60, '']
        for name, who in sorted(users):
            out.append(f'{name}: {"; ".join(dict.fromkeys(who))}' if who else name)
        out += ['', text]
    return '\n'.join(out) + '\n'


if __name__ == '__main__':
    wrong = []
    for folder, file in OUT.items():
        text = page(folder)
        if '--check' in sys.argv:
            wrong += [] if file.exists() and file.read_text('utf-8') == text else [file.relative_to(REPO).as_posix()]
        else:
            file.write_text(text, 'utf-8', newline='\n')
            print(file.relative_to(REPO).as_posix(), f'{len(text) / 1024:.0f} KB,', text.count('\n' + '-' * 60), 'licenses')
    if wrong:
        sys.exit('Run tools/licenses.py: ' + ', '.join(wrong) + ' is out of date')