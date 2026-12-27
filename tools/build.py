"""Builds PartyUp's package and the PartyUp Manager for Windows, on Linux or Windows.

    python tools/build.py <where to put them> [partyup] [manager]

Without a name it builds both. PartyUp comes as two zips: PartyUp-<version>.zip for the Manager and GitHub, and
thunderstore-PartyUp-<version>.zip, which is checked against Thunderstore's rules. That one has the same files, and
what's in thunderstore/ on top: "Finish Installing", because mod managers leave the plugin out (docs/platforms.md).
The changelog of a test build is different as well: the Manager reads the full tag there, and Thunderstore only knows
plain versions.

It needs Rust with the x86_64-pc-windows-gnu target, MinGW-w64 and CMake, and
steam_api64.dll from the Steamworks SDK in package/bin. The Linux ones come from tools/linux/build.sh.

Compilers leave the paths of the files they read inside a program, and your user name is in those. This leaves
them out, looks for them afterwards, and stops if there's one.
"""
import json, os, re, shutil, struct, subprocess, sys, time, zipfile
from pathlib import Path

REPO, HOME, TARGET = Path(__file__).resolve().parent.parent, Path.home(), 'x86_64-pc-windows-gnu'


def version(changelog):
    """The full tag, like 1.8.0-labs.1. Cargo.toml and manifest.json don't always have the last part."""
    return re.search(r'(?m)^## (\S+)', changelog.read_text('utf-8'))[1]


def cargo(folder):
    """Builds what's in the folder, and says where it is."""
    hide = [f'--remap-path-prefix={p}={to}' for p, to in ((HOME, 'home'), (REPO, 'PartyUp'))]
    env = {**os.environ, 'CARGO_ENCODED_RUSTFLAGS': '\x1f'.join(hide)}
    flags = 'CFLAGS_' + TARGET.replace('-', '_')
    env[flags] = f'{env.get(flags, "")} -ffile-prefix-map={HOME.as_posix()}=home'.strip()
    out = Path(env.setdefault('CARGO_TARGET_DIR', str(folder / 'target')))
    subprocess.run(['cargo', 'build', '--release', '--locked', '--target', TARGET], cwd=folder, env=env, check=True)
    return out / TARGET / 'release'


def private(name, data):
    """Stops when the home folder is in there."""
    for p in {str(HOME), HOME.as_posix()}:
        at = max(data.find(p.encode()), data.find(p.encode('utf-16-le')))
        if at >= 0:
            sys.exit(f'{name} has your home folder in it: {data[max(0, at - 40):at + 120]!r}')


def packed(made, files):
    part = made.with_suffix('.part')
    with zipfile.ZipFile(part, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name, data in sorted(files.items()):
            about = zipfile.ZipInfo.from_file(REPO / 'package' / name, name) if (REPO / 'package' / name).exists() else zipfile.ZipInfo(name, time.localtime()[:6])
            if name.endswith('.sh'):  # so it can be run on Linux
                about.create_system, about.external_attr = 3, 0o100755 << 16
            z.writestr(about, data, zipfile.ZIP_DEFLATED, 9)
    part.replace(made)
    return made


def finishing(files, version):
    """What only Thunderstore's package has: "Finish Installing", for whoever gets it from a mod manager. The plugin and
    the helper are in the mod's folder a second time, because that's the folder a mod manager looks after."""
    extra, mod = REPO / 'thunderstore', 'mods/ZeroFoxtrotAlpha.PartyUp/'
    said = lambda text: text.replace('@version@', version).replace('\r\n', '\n')
    new = {}
    for p in (p for p in (extra / 'mod').rglob('*') if p.is_file()):
        text = said(p.read_text('utf-8'))
        new[mod + p.relative_to(extra / 'mod').as_posix()] = (text.replace('\n', '\r\n') if p.suffix == '.cmd' else text).encode('utf-8')
    for name in ('plugins/PartyUp.dll', 'bin/PartyUpSteam.exe', 'bin/steam_api64.dll'):
        new[f'{mod}finish/{name}'] = files[name]
    words = ''.join(f'\t\t"{name}" "{text}"\n' for name, text in ((n, t.replace('\n', '\\n')) for n, t in json.loads((extra / 'texts.json').read_text('utf-8')).items()))
    new[mod + 'mod/resource/partyup_finish_english.txt'] = b'\xff\xfe' + f'"lang"\n{{\n\t"Language" "english"\n\t"Tokens"\n\t{{\n{words}\t}}\n}}\n'.encode('utf-16-le')
    if set(new) & set(files):
        sys.exit(f'thunderstore/ would replace {sorted(set(new) & set(files))}')
    about = json.loads(files[mod + 'mod.json'].decode('utf-8'))
    for part, more in json.loads((extra / 'mod.json').read_text('utf-8')).items():
        about[part] += more
    new[mod + 'mod.json'] = (json.dumps(about, indent='\t', ensure_ascii=False) + '\n').encode('utf-8')
    page, n = re.subn(r'(?s)## Install\n.*?(?=\n## )', lambda _: said((extra / 'install.md').read_text('utf-8')).rstrip() + '\n', files['README.md'].decode('utf-8').replace('\r\n', '\n'))
    if n != 1:
        sys.exit('package/README.md has no "## Install" for thunderstore/install.md to go to')
    new['README.md'] = page.encode('utf-8')
    # One more line at the end of what's new.
    news = files['CHANGELOG.md'].decode('utf-8').replace('\r\n', '\n').split('\n## ', 2)
    news[1] = news[1].rstrip() + '\n' + said((extra / 'changelog.md').read_text('utf-8'))
    new['CHANGELOG.md'] = '\n## '.join(news).encode('utf-8')
    return {**files, **new}


def thunderstore(files):
    """The package the way Thunderstore wants it. Stops if it would turn it down."""
    about = json.loads(files['manifest.json'].decode('utf-8'))
    files = finishing(files, about['version_number'])
    icon = files['icon.png']
    rules = {
        'manifest.json starts with a BOM': files['manifest.json'][:1] == b'{',
        'the name': re.fullmatch(r'\w{1,128}', about['name'], re.A),
        'the version': re.fullmatch(r'\d+\.\d+\.\d+', about['version_number']),
        'the description, 250 letters at most': 0 < len(about['description']) <= 250,
        'the website': about['website_url'].startswith('https://'),
        'the dependencies': isinstance(about['dependencies'], list) and all(re.fullmatch(r'[\w-]+-\w+-\d+\.\d+\.\d+', d, re.A) for d in about['dependencies']),
        'icon.png, 256 by 256': icon[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>II', icon[16:24]) == (256, 256),
        'README.md': files['README.md'].decode('utf-8').strip(),
    }
    wrong = [what for what, fine in rules.items() if not fine]
    if wrong:
        sys.exit(f'Thunderstore would turn this down: {", ".join(wrong)}')
    full = version(REPO / 'package/CHANGELOG.md').encode()
    return {**files, 'CHANGELOG.md': files['CHANGELOG.md'].replace(b'## ' + full, b'## ' + about['version_number'].encode(), 1)}


def partyup(out):
    pkg = REPO / 'package'
    if not (pkg / 'bin/steam_api64.dll').exists():
        sys.exit('Put steam_api64.dll from the Steamworks SDK (redistributable_bin/win64) in package/bin first.')
    built = cargo(REPO / 'plugin')
    for name, to in (('PartyUp.dll', 'plugins'), ('PartyUpSteam.exe', 'bin')):
        private(name, (built / name).read_bytes())
        (pkg / to).mkdir(exist_ok=True)
        shutil.copy2(built / name, pkg / to / name)
    files = {p.relative_to(pkg).as_posix(): p.read_bytes() for p in pkg.rglob('*') if p.is_file()}
    name = f'PartyUp-{version(pkg / "CHANGELOG.md")}.zip'
    return packed(out / name, files), packed(out / f'thunderstore-{name}', thunderstore(files))


def manager(out):
    made = out / f'PartyUp-Manager-{version(REPO / "installer/CHANGELOG.md")}.exe'
    exe = cargo(REPO / 'installer') / 'PartyUp-Manager.exe'
    private(made.name, exe.read_bytes())
    shutil.copy2(exe, made)
    return made,


def scripts(out):
    """The one command for Linux: docs/install.sh for everybody, and the same as a file that gets the versions for testing."""
    usual = (REPO / 'docs/install.sh').read_bytes()
    line = 'https://zerofoxtrotalpha.github.io/PartyUp-TF2/install.sh'
    mine = f'https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/download/manager-{version(REPO / "installer/CHANGELOG.md")}/install-testing.sh'
    testing = usual
    for old, new in ((line, mine), ('    track=stable\n', '    track=testing\n'), ("""#   ... | sh -s -- --testing       gets the versions for testing. Without it, you're back on the usual ones.\n""", f"""#\n# This one gets the versions for testing. Once the usual version has a Manager for Linux, this one brings you back to it:\n#   curl -fsSL {line} | sh\n""")):
        if testing.count(old.encode()) != 1:
            sys.exit(f'docs/install.sh has changed: {old!r}')
        testing = testing.replace(old.encode(), new.encode())
    made = out / 'install.sh', out / 'install-testing.sh'
    for file, data in zip(made, (usual, testing)):
        file.write_bytes(data)
    return made


if __name__ == '__main__':
    parts = {'partyup': partyup, 'manager': manager, 'scripts': scripts}
    if len(sys.argv) < 2 or not set(sys.argv[2:]) <= set(parts):
        sys.exit(__doc__)
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[2:] or parts:
        for made in parts[name](out):
            print(f'{made} {made.stat().st_size / 1e6:.1f} MB', flush=True)
