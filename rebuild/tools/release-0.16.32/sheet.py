"""Pictures of the same size side by side on one: python -I sheet.py <out.webp> <across> <px each> <quality> [round] <picture...>
(round: each going to nothing towards a circle's edge. The bang's smoke fills the box it was worked out in, and had its corners.)"""
import sys
from PIL import Image, ImageChops
out, across, px, q = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]); fs = sys.argv[5:]
mask = None
if fs[0] == 'round':
    fs = fs[1:]; mask = Image.new('L', (px, px)); h = (px - 1) / 2
    soft = lambda d: max(0.0, min(1.0, (1.03 - d) / 0.23)); smooth = lambda k: k * k * (3 - 2 * k)
    mask.putdata([round(255 * smooth(soft((((x - h) / h) ** 2 + ((y - h) / h) ** 2) ** 0.5))) for y in range(px) for x in range(px)])
rows = -(-len(fs) // across); s = Image.new('RGBA', (across * px, rows * px), (0, 0, 0, 0))
for i, f in enumerate(fs):
    # (Made smaller with its colour weighed by how solid it is, or its edge goes dark.)
    im = Image.open(f).convert('RGBa').resize((px, px), Image.LANCZOS).convert('RGBA')
    if mask: im.putalpha(ImageChops.multiply(im.getchannel('A'), mask))
    s.paste(im, ((i % across) * px, (i // across) * px))
s.save(out, quality=q, method=6, alpha_quality=88); print(out, s.size, len(fs))
