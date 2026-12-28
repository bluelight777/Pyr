#!/usr/bin/env python3
"""A film of all of Pyr's windows as they stood on the screen, sixty pictures a second, from what a development build
wrote of each of them by itself (`PYR_DEV_FILM`, `12 all`: crates/app/src/dev_film.rs).

  python3 tools/film-windows.py <folder> <out.mp4> --at 3840,0,1920,1080 [--ground <picture>] [--from 2] [--to 40]
      [--words <file>] [--font <file.ttf>] [--sheet <out.jpg>] [--jobs 5]

--at      which part of the desktop is seen (left, top, width, height, in pixels)
--from    how far in it begins, and --to: how far in it ends (seconds)
--words   what's said under it, a line each: from when, till when, and the words ("2.5 6 Snaps to the edge")
--sheet   some of its pictures on one sheet as well, to look it over

Windows rounds a window's corners, draws a line round it and has it cast a shadow: so does this. Where a window's
being moved, it's between two of its places as much as the picture is between the two moments. And the mouse is drawn
where it was: what the windows heard of it, and the hand's own while it has hold of one.
"""
import argparse
import bisect
import math
import multiprocessing
import os
import re
import subprocess

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROUND, FPS = 12, 60


def smooth(k):
    k = min(1.0, max(0.0, k))
    return k * k * (3 - 2 * k)


class Moves:
    """Where everything was, and when."""

    def __init__(self, folder):
        self.at, self.hand, heard = {}, [], []
        for line in open(os.path.join(folder, 'moves.txt'), encoding='utf-8'):
            t, who, *rest = line.split()
            t = float(t)
            if who == 'mouse':
                heard.append((t, rest[0], rest[1], float(rest[2]), float(rest[3])))
            elif who == 'hand':
                self.hand.append((t, None if rest == ['gone'] else (float(rest[0]), float(rest[1]))))
            else:
                self.at.setdefault(who, []).append((t, None if rest == ['gone'] else tuple(map(float, rest))))
        self.times = {who: [p[0] for p in all] for who, all in self.at.items()}
        self.pictures = {}
        for f in sorted(os.listdir(folder)):
            m = re.fullmatch(r'(\w+)-(\d+)\.jpg', f)
            if m:
                self.pictures.setdefault(m[1], []).append((int(m[2]) / 100, os.path.join(folder, f)))
        self.taken = {who: [p[0] for p in all] for who, all in self.pictures.items()}
        self.presses = []
        self.path = self.mouse(heard)

    def rect(self, who, t):
        """where a window was: None while it wasn't to be seen"""
        all, i = self.at.get(who, []), bisect.bisect_right(self.times.get(who, []), t) - 1
        if i < 0 or all[i][1] is None:
            return None
        r = all[i][1]
        if i + 1 < len(all) and all[i + 1][1] is not None:
            (a, _), (b, s) = all[i], all[i + 1]
            # (On its way, and not put somewhere else at once.)
            if b - a < 45 and max(abs(p - q) for p, q in zip(r, s)) < 260:
                k = (t - a) / max(b - a, 0.01)
                return tuple(p + (q - p) * k for p, q in zip(r, s))
        return r

    def held(self, t):
        """where the hand was that had hold of a window then, if one did"""
        i = bisect.bisect_right([h[0] for h in self.hand], t) - 1
        return self.hand[i][1] if i >= 0 else None

    def mouse(self, heard):
        """the mouse's way over the screen"""
        holds, since = [], None
        for t, at in self.hand:
            if at is None and since is not None:
                holds.append((since, t))
                since = None
            elif at is not None and since is None:
                since = t
        if since is not None:
            holds.append((since, 1e12))
        way = [(t, at) for t, at in self.hand if at is not None]
        for t, whose, what, x, y in heard:
            if any(a - 60 <= t <= b + 120 for a, b in holds) and what != 'press':
                continue
            r = self.rect(whose, t)
            if r is None:
                continue
            at = (r[0] + x, r[1] + y)
            if what == 'press':
                self.presses.append((t, at))
            if not any(a <= t <= b for a, b in holds):
                way.append((t, at))
        way.sort(key=lambda p: p[0])
        return way

    def pointer(self, t):
        ts = [p[0] for p in self.path]
        i = bisect.bisect_right(ts, t) - 1
        if i < 0:
            return self.path[0][1] if self.path else None
        if i + 1 >= len(self.path):
            return self.path[i][1]
        (a, p), (b, q) = self.path[i], self.path[i + 1]
        far = math.dist(p, q)
        # (Said to be somewhere else: a hand gets there by moving, and it's there as it's said to be.)
        takes = b - a if b - a < 120 else min(b - a, max(220.0, min(700.0, far * 0.9)))
        k = (t - (b - takes)) / max(takes, 0.01)
        k = smooth(k) if takes < b - a or b - a >= 120 else min(1.0, max(0.0, k))
        return p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k

    def picture(self, who, t, size):
        all, i = self.pictures.get(who, []), bisect.bisect_right(self.taken.get(who, []), t) - 1
        if not all:
            return None
        im = Image.open(all[max(i, 0)][1]).convert('RGB')
        return im if im.size == size else im.resize(size, Image.LANCZOS)


def corners(size, r):
    """a window's shape, round at its corners (0 to 255)"""
    w, h = size
    m = np.full((h, w), 255, np.uint8)
    if r > 0:
        a = np.arange(r) + .5
        d = np.hypot(r - a[None, :], r - a[:, None])
        c = (np.clip(r + .5 - d, 0, 1) * 255 + .5).astype(np.uint8)
        m[:r, :r], m[:r, -r:], m[-r:, :r], m[-r:, -r:] = c, c[:, ::-1], c[::-1], c[::-1, ::-1]
    return m


def cast(size, soft, dark):
    """the shadow of a window that big, `soft` past its edges all round"""
    def side(n):
        x = np.arange(n + 2 * soft) + .5 - soft
        s = soft / 2.6
        e = np.vectorize(math.erf)
        return (e(x / s) - e((x - n) / s)) / 2
    return Image.fromarray((np.outer(side(size[1]), side(size[0])) * dark * 255).clip(0, 255).astype(np.uint8), 'L')


KEPT = {}


def kept(what, make):
    if what not in KEPT:
        if len(KEPT) > 60:
            KEPT.clear()
        KEPT[what] = make()
    return KEPT[what]


ARROW = [(0, 0), (0, 16.5), (3.8, 13), (6.4, 19), (9.2, 17.8), (6.6, 12), (11.8, 12)]


def pointer(slant):
    """the mouse as it's drawn, white with a dark edge: an arrow, or two at a slant where a corner's pulled"""
    k, side = 4, 60
    im = Image.new('RGBA', (side * k, side * k))
    d = ImageDraw.Draw(im)
    if slant:
        c, a = side / 2, 11.5
        pts = [(-a, -a), (-a + 9, -a), (-a + 5.6, -a + 3.4), (a - 3.4, a - 5.6), (a, a - 9), (a, a), (a - 9, a), (a - 5.6, a - 3.4), (-a + 3.4, -a + 5.6), (-a, -a + 9)]
        pts = [((c + x) * k, (c + y) * k) for x, y in pts]
    else:
        pts = [((12 + x * 1.55) * k, (12 + y * 1.55) * k) for x, y in ARROW]
    d.line(pts + pts[:2], fill=(16, 14, 18, 255), width=int(3.4 * k), joint='curve')
    d.polygon(pts, fill=(255, 255, 255, 255))
    return im.resize((side, side), Image.LANCZOS)


class Film:
    def __init__(self, a):
        self.a, self.m = a, Moves(a.folder)
        self.l, self.t, self.w, self.h = map(int, a.at.split(','))
        g = Image.open(a.ground).convert('RGB') if a.ground else Image.new('RGB', (self.w, self.h), (44, 40, 58))
        k = max(self.w / g.width, self.h / g.height)
        g = g.resize((math.ceil(g.width * k), math.ceil(g.height * k)), Image.LANCZOS)
        self.ground = g.crop(((g.width - self.w) // 2, (g.height - self.h) // 2, (g.width - self.w) // 2 + self.w, (g.height - self.h) // 2 + self.h))
        self.words = []
        if a.words:
            for line in open(a.words, encoding='utf-8'):
                if line.strip():
                    f, t, said = line.strip().split(None, 2)
                    self.words.append((float(f) * 1000, float(t) * 1000, said))
            self.font = ImageFont.truetype(a.font, 40) if a.font else ImageFont.load_default(40)

    def window(self, o, who, t):
        r = self.m.rect(who, t)
        if r is None:
            return
        x, y, w, h = r
        size = (max(1, round(w)), max(1, round(h)))
        at = (round(x) - self.l, round(y) - self.t)
        if at[0] >= self.w or at[1] >= self.h or at[0] + size[0] <= 0 or at[1] + size[1] <= 0:
            return
        im = self.m.picture(who, t, size)
        if im is None:
            return
        # (One that fills the screen is square, and casts none.)
        full = size[0] >= self.w and size[1] >= self.h
        if not full:
            for soft, dark, down in ((72, .46, 20), (16, .30, 4)):
                o.paste((6, 4, 12), (at[0] - soft, at[1] - soft + down), kept(('cast', size, soft), lambda: cast(size, soft, dark)))
            edge = (size[0] + 2, size[1] + 2)
            o.paste((74, 68, 84), (at[0] - 1, at[1] - 1), kept(('edge', edge), lambda: Image.fromarray(corners(edge, ROUND + 1), 'L')))
        o.paste(im, at, kept(('round', size, full), lambda: Image.fromarray(corners(size, 0 if full else ROUND), 'L')))

    def picture(self, t):
        o = self.ground.copy()
        for who in sorted(self.m.at, key=lambda w: (w != 'pyr', w)):
            self.window(o, who, t)
        for a, b, said in self.words:
            k = min((t - a) / 260, (b - t) / 260)
            if k > 0:
                self.says(o, said, smooth(k))
        for p, (x, y) in self.m.presses:
            k = (t - p) / 420
            if 0 <= k < 1:
                n = 96
                ring = kept(('ring', int(k * 24)), lambda: self.ring(int(k * 24) / 24, n))
                o.paste((255, 255, 255), (round(x - self.l) - n // 2, round(y - self.t) - n // 2), ring)
        at = self.m.pointer(t)
        if at:
            a, b = self.m.held(t), None
            if a:
                b = [self.m.rect(w, t - 40) for w in self.m.at if w != 'pyr'], [self.m.rect(w, t + 40) for w in self.m.at if w != 'pyr']
            slant = bool(b) and any(p and q and abs(p[2] - q[2]) > .6 for p, q in zip(*b))
            im = kept(('mouse', slant), lambda: pointer(slant))
            d = 30 if slant else 12
            o.paste(im, (round(at[0] - self.l) - d, round(at[1] - self.t) - d), im)
        return o

    @staticmethod
    def ring(k, n):
        y, x = np.mgrid[:n, :n] + .5 - n / 2
        d = np.hypot(x, y)
        r = 10 + 28 * (1 - (1 - k) ** 2)
        return Image.fromarray((np.clip(2.6 - np.abs(d - r), 0, 1) * (1 - k) * 210).astype(np.uint8), 'L')

    def says(self, o, said, a):
        l, t, r, b = self.font.getbbox(said)
        w, h = r - l, b - t
        im = Image.new('L', (w + 80, h + 60))
        ImageDraw.Draw(im).text((40 - l, 30 - t), said, 255, self.font)
        at = ((self.w - im.width) // 2, self.h - 92 - h // 2)
        soft = kept(('said', said), lambda: Image.fromarray((np.clip(blur(np.asarray(im).astype(np.float32), 9) * 1.5, 0, 235)).astype(np.uint8), 'L'))
        o.paste((8, 6, 16), (at[0], at[1] + 3), soft.point(lambda v: int(v * a)))
        o.paste((255, 250, 242), at, im.point(lambda v: int(v * a)))


def blur(a, s):
    x = np.arange(-3 * s, 3 * s + 1)
    k = np.exp(-x * x / (2 * s * s))
    k /= k.sum()
    a = np.apply_along_axis(lambda v: np.convolve(v, k, 'same'), 0, a)
    return np.apply_along_axis(lambda v: np.convolve(v, k, 'same'), 1, a)


FILM = None


def begins(a):
    global FILM
    FILM = Film(a)


def drawn(t):
    return FILM.picture(t).tobytes()


def main():
    p = argparse.ArgumentParser()
    p.add_argument('folder'), p.add_argument('out')
    p.add_argument('--at', required=True), p.add_argument('--ground'), p.add_argument('--words'), p.add_argument('--font'), p.add_argument('--sheet')
    p.add_argument('--from', dest='since', type=float, default=0), p.add_argument('--to', type=float), p.add_argument('--jobs', type=int, default=5)
    a = p.parse_args()
    f = Film(a)
    end = a.to if a.to else max(t[-1] for t in f.m.taken.values()) / 1000
    times = [a.since * 1000 + i * 1000 / FPS for i in range(int((end - a.since) * FPS))]
    if a.sheet:
        n, cols, w = 24, 4, 640
        h = w * f.h // f.w
        s = Image.new('RGB', (cols * w, n // cols * h))
        for i in range(n):
            s.paste(f.picture(times[(len(times) - 1) * i // (n - 1)]).resize((w, h), Image.LANCZOS), (i % cols * w, i // cols * h))
        s.save(a.sheet, quality=88)
    if a.out == '-':
        return
    ff = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{f.w}x{f.h}', '-r', str(FPS), '-i', '-', '-c:v', 'libx264',
                           '-crf', '17', '-preset', 'medium', '-pix_fmt', 'yuv420p', '-color_range', 'tv', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709',
                           '-vf', 'scale=out_color_matrix=bt709:out_range=tv', '-movflags', '+faststart', a.out], stdin=subprocess.PIPE)
    with multiprocessing.Pool(a.jobs, begins, (a,)) as pool:
        for i, b in enumerate(pool.imap(drawn, times, chunksize=6)):
            ff.stdin.write(b)
            if i % 300 == 0:
                print(f'{i} of {len(times)}', flush=True)
    ff.stdin.close()
    print('over' if ff.wait() == 0 else 'ffmpeg failed')


if __name__ == '__main__':
    main()
