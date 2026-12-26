"""The prize wheel's pictures (prizewheel.py) as the app has them: python -I prizewheel-pack.py <where they are> <the app's assets/casino>"""
import os, sys
from PIL import Image
at, to = sys.argv[1:3]
for name, wide, q in (('disk', 1024, 90), ('rim', 1024, 90), ('hub', 256, 92), ('pointer', 160, 92)):
    im = Image.open(os.path.join(at, name + '.png')).convert('RGBA'); k = wide / im.size[0]
    # (Made smaller with its colour weighed by how solid it is, or its edge goes dark.)
    im = im.convert('RGBa').resize((wide, round(im.size[1] * k)), Image.LANCZOS).convert('RGBA')
    f = os.path.join(to, f'bombwheel-{name}.webp'); im.save(f, quality=q, method=6, alpha_quality=92); print(f, im.size, os.path.getsize(f))
