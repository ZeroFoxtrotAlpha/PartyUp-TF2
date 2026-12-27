"""Draws every picture that isn't part of a window: the Manager in Steam's library, and its icon in the app menu.
All of it comes from PartyUp's logo, its colors and its fonts.

Needs rsvg-convert (Ubuntu: apt install librsvg2-bin). Run it from anywhere:

    python3 tools/pictures.py    the pictures in installer/assets/steam and installer/assets/app"""
import math, os, shutil, subprocess, tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FONTS = REPO / 'installer' / 'assets'
AMBER, STAR, BLUE, HIGH, LOW, INK, TEXT = '#FFAA3C', '#FFD25A', '#5A8CC8', '#1C2A48', '#0B1220', '#1A1206', '#EDF2FB'


def person(x, base, s, color, head=19, wide=33, tall=33, up=53):
    """Half an ellipse for shoulders and a circle for a head, like in the logo."""
    return (f'<circle cx="{x:.1f}" cy="{base - up * s:.1f}" r="{head * s:.1f}" fill="{color}"/>'
            f'<path d="M{x - wide * s:.1f} {base:.1f} a{wide * s:.1f} {tall * s:.1f} 0 0 1 {2 * wide * s:.1f} 0 z" fill="{color}"/>')


def star(x, y, r, color=STAR):
    pts = []
    for i in range(10):
        a = math.pi * i / 5 - math.pi / 2
        d = r if i % 2 == 0 else r * 0.44
        pts.append(f'{x + d * math.cos(a):.1f},{y + d * math.sin(a):.1f}')
    return f'<polygon points="{" ".join(pts)}" fill="{color}"/>'


def party(x, base, s):
    """The three people and the leader's star. x is the middle and base where they stand. s = 1 is the logo's own size:
    166 wide and 140 high."""
    return (person(x - 50 * s, base, s, BLUE) + person(x + 50 * s, base, s, BLUE)
            + star(x, base - 107 * s, 33 * s) + person(x, base, s, AMBER, 24.5, 44, 40, 70))


def words(x, y, size, text, color=TEXT, spacing=0.02, anchor='middle'):
    return f'<text x="{x:.1f}" y="{y:.1f}" font-family="Chakra Petch SemiBold, Chakra Petch" font-weight="600" font-size="{size:.1f}" letter-spacing="{size * spacing:.2f}" fill="{color}" text-anchor="{anchor}">{text}</text>'


def ground(w, h, x, y, r):
    """The dark blue behind everything, with some light around the star."""
    return (f'<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{HIGH}"/><stop offset="1" stop-color="{LOW}"/></linearGradient>'
            f'<radialGradient id="l" gradientUnits="userSpaceOnUse" cx="{x:.0f}" cy="{y:.0f}" r="{r:.0f}"><stop offset="0" stop-color="{AMBER}" stop-opacity=".30"/><stop offset=".45" stop-color="{BLUE}" stop-opacity=".12"/><stop offset="1" stop-color="{BLUE}" stop-opacity="0"/></radialGradient></defs>'
            f'<rect width="{w}" height="{h}" fill="url(#g)"/><rect width="{w}" height="{h}" fill="url(#l)"/>')


def crowd(w, base, s, x, gap):
    """Everyone else who's playing: rows of people that get darker further back. There's room around the party at x."""
    out = ''
    for lift, size, step, color in ((78, 0.62, 62, '#18243E'), (44, 0.78, 78, '#1F2F50'), (0, 1.0, 100, '#2A3F69')):
        n = int(w / (step * s)) + 2
        for i in range(-n, n + 1):
            px = x + (i + (0.5 if lift == 44 else 0)) * step * s
            if -60 * s < px < w + 60 * s and (lift or abs(px - x) > gap * s):
                out += person(px, base - lift * s, size * s, color)
    return out


def floor(w, h, base):
    return f'<rect y="{base - 0.5:.1f}" width="{w}" height="{h - base + 1:.1f}" fill="{LOW}"/>'


def scene(w, h, base, s, x=None):
    x = w / 2 if x is None else x
    return ground(w, h, x, base - 100 * s, 330 * s) + crowd(w, base, s, x, 120) + floor(w, h, base) + party(x, base, s)


def name(x, y, size):
    """The app's name on two lines: PARTYUP, and MANAGER spread to about the same width."""
    return words(x, y, size, 'PARTYUP') + words(x, y + size * 0.62, size * 0.42, 'MANAGER', AMBER, 0.42)


def beside(w, h, s, x, tx, ty, size):
    """For wide pictures: the party on one side and the name next to it."""
    base = h / 2 + 70 * s
    return ground(w, h, x, base - 100 * s, 300 * s) + party(x, base, s) + name(tx, ty, size)


def icon(w):
    s = w / 256
    return (f'<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{HIGH}"/><stop offset="1" stop-color="#0E182C"/></linearGradient></defs>'
            f'<path d="M0 0 H{w} V{w} H0 z" fill="url(#g)"/>' + party(w / 2, 202 * s, 1.24 * s))


LIBRARY = {
    'capsule.png': (600, 900, lambda w, h: scene(w, h, 600, 2.55) + name(w / 2, 740, 118)),
    'header.png': (920, 430, lambda w, h: beside(w, h, 1.9, 235, 630, 228, 98)),
    'hero.png': (1920, 620, lambda w, h: scene(w, h, 500, 2.5)),
    'logo.png': (1280, 440, lambda w, h: name(w / 2, 235, 270)),
}
APP = {'icon.png': (256, 256, lambda w, h: icon(w))}


def draw(folder, pictures):
    folder.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        # A copy, because fontconfig can leave a file of its own next to the fonts.
        for font in FONTS.glob('*.ttf'):
            shutil.copy(font, tmp)
        conf = Path(tmp) / 'fonts.conf'
        conf.write_text(f'<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig><dir>{tmp}</dir><cachedir>{tmp}</cachedir></fontconfig>', 'utf-8')
        for file, (w, h, what) in pictures.items():
            svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{what(w, h)}</svg>'
            png = subprocess.run(['rsvg-convert'], input=svg.encode(), check=True, stdout=subprocess.PIPE, env={**os.environ, 'FONTCONFIG_FILE': str(conf)}).stdout
            (folder / file).write_bytes(png)
            print(f'{folder.relative_to(REPO).as_posix()}/{file}  {w}x{h}  {(folder / file).stat().st_size / 1024:.0f} KB')


if __name__ == '__main__':
    draw(FONTS / 'steam', LIBRARY)
    draw(FONTS / 'app', APP)
