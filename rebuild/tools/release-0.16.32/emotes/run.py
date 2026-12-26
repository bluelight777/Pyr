"""run.py: one emote's pictures, by Blender (5.2, in the background; its own Python has all that's needed).

  blender --background --factory-startup --threads 4 --python-exit-code 3 --python run.py -- <act> 0 192 1 384 48 out/<act>

<act> is a name in `acts*.py` (`ACTS`), then from, to and step, how big, how many samples, and where to. "3,17,18 -" for from and to: those pictures alone. REST: how
long to wait after each, for the graphics card's sake. Two or three can run beside each other; look for pictures that came out black then (`bad.py`), and do those again."""
import sys, time, os
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from kit import *
import acts, importlib
a = sys.argv[sys.argv.index('--') + 1:]
which, step, size, spp, out = a[0], int(a[3]), int(a[4]), int(a[5]), a[6]
# (from and to, or those with commas between them and a - for the other)
these = [int(i) for i in a[1].split(',') if i] if a[2] == '-' else list(range(int(a[1]), int(a[2]), step))
out = os.path.abspath(out)
os.makedirs(out, exist_ok=True)
S = Stage(size=size, samples=spp, frame=4.3, up=0.62)
A = acts.Act(S)
N = 192
ACT = acts.ACTS.get(which)
for m in ('acts2', 'acts3', 'acts4', 'acts5', 'acts6', 'acts7', 'acts8'):
    if ACT is None and os.path.exists(os.path.join(HERE, m + '.py')):
        ACT = importlib.import_module(m).ACTS.get(which)
REST = float(os.environ.get('REST', '0.12'))
t0, made = time.time(), 0.0
for i in these:
    t1 = time.time()
    S.begin()
    S.warp = None
    ACT(A, i / N)
    made += time.time() - t1
    S.end(f'{out}/{i:03d}.png')
    time.sleep(REST)
n = len(these)
print(f'{which}: {n} pictures, {(time.time() - t0) / n:.2f} s each ({made / n:.2f} making it)')
