"""pack.py <where to> [act ...]: the emotes' pictures (out/<act>/000.png to 191.png, `run.py`) as the reels Pyr plays: one for each, big; `all.mp4`, all of them small, eight
across and four down; `quick.mp4`, those on the bar and the one on the button. A reel's picture has its colours above, dimmed by how much of them there is, and that under
them. (With names given, only theirs.)"""
import sys, os, re, subprocess
import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__)).replace('\\', '/') + '/'
N, BIG, SMALL, BAR = 192, 360, 128, 96
# (The order they're in in the app: `EMOTES`, `QUICK` and `ON_THE_BUTTON` in crates/app/src/casino/emotes.rs.)
ORDER = 'laugh rofl nice gg allin love wow think cool shades fire dance king rich rain aces cry river angry rage mindblown badbeat sob boss lol bag popcorn salty sleep fish clown chicken'.split()
QUICK = 'gg nice rofl rage shades allin laugh'.split()


def edge(n, w):
    """Whatever leaves the picture fades as it goes."""
    x = (np.arange(n) + 0.5) / n
    k = np.clip(np.minimum(x, 1 - x) / w, 0, 1)
    k = k * k * (3 - 2 * k)
    return (k[:, None] * k[None])[..., None].astype(np.float32)


def picture(act, i):
    a = np.asarray(Image.open(f'{HERE}out/{act}/{i:03d}.png').convert('RGBA')).astype(np.float32) / 255
    a[..., 3:] *= edge(a.shape[0], 0.028)
    a[..., :3] *= a[..., 3:]
    return a


def smaller(a, size):
    if a.shape[0] != size:
        a = np.stack([np.asarray(Image.fromarray(a[..., c]).resize((size, size), Image.LANCZOS)) for c in range(4)], -1)
    a = np.clip(a, 0, 1)
    a[..., :3] = np.minimum(a[..., :3], a[..., 3:])
    return a


def both(a):
    return (np.concatenate([a[..., :3], np.repeat(a[..., 3:], 3, 2)]) * 255 + 0.5).astype(np.uint8)


def film(pictures, w, h, out, crf):
    p = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{w}x{h}', '-r', '60', '-i', '-', '-vf', 'scale=out_range=pc:out_color_matrix=bt709:flags=accurate_rnd+full_chroma_int,format=yuvj420p',
                          '-c:v', 'libx264', '-threads', '4', '-preset', 'veryslow', '-crf', str(crf), '-profile:v', 'high', '-bf', '0', '-refs', '4', '-g', '600', '-keyint_min', '600', '-sc_threshold', '0', '-x264-params', 'weightp=0:aq-mode=3:deblock=0,0:psy-rd=0.6,0',
                          '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'pc', '-movflags', '+faststart', '-map_metadata', '-1', '-fflags', '+bitexact', '-flags:v', '+bitexact', out], stdin=subprocess.PIPE)
    for f in pictures:
        p.stdin.write(f.tobytes())
    p.stdin.close()
    assert p.wait() == 0
    print(os.path.basename(out), os.path.getsize(out) // 1024, 'KB', flush=True)


def tiles(names, across, size):
    """All of `names`, `size` each, side by side; each a little further on than the one before it, so they don't all do what they do at once."""
    down = (len(names) + across - 1) // across
    kept = {}
    for j, act in enumerate(names):
        kept[act] = np.stack([(smaller(picture(act, i), size) * 255 + 0.5).astype(np.uint8) for i in range(N)])
    for i in range(N):
        a = np.zeros((down * size, across * size, 4), np.float32)
        for j, act in enumerate(names):
            y, x = j // across * size, j % across * size
            a[y:y + size, x:x + size] = kept[act][(i + j * 37) % N].astype(np.float32) / 255
        yield both(a)


if __name__ == '__main__':
    out = sys.argv[1].rstrip('/') + '/'
    os.makedirs(out, exist_ok=True)
    only = sys.argv[2:]
    assert len(ORDER) == 32 == len(set(ORDER))
    for act in only or ORDER:
        if act in ORDER:
            film((both(smaller(picture(act, i), BIG)) for i in range(N)), BIG, 2 * BIG, f'{out}{act}.mp4', 19)
    if not only or 'all' in only:
        film(tiles(ORDER, 8, SMALL), 8 * SMALL, 8 * SMALL, out + 'all.mp4', 20)
    if not only or 'quick' in only:
        film(tiles(QUICK, len(QUICK), BAR), len(QUICK) * BAR, 2 * BAR, out + 'quick.mp4', 18)
