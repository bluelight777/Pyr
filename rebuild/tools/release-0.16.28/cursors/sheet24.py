# All the sets as Pyr has them: big, and at real size on dark and light, with where each clicks
from PIL import Image, ImageDraw, ImageFont
import json, sys
order = sys.argv[2].split(','); cols = int(sys.argv[3]); mark = len(sys.argv) > 4
sets = json.load(open('sets.json')); K = ['normal', 'pointing', 'typing', 'dragging']
CW, CH = 470, 214
f = ImageFont.truetype('C:/Windows/Fonts/segoeuib.ttf', 19)
rows = -(-len(order) // cols)
s = Image.new('RGB', (CW * cols + 20, CH * rows + 20), (26, 22, 19)); d = ImageDraw.Draw(s)
for i, n in enumerate(order):
    x, y = 14 + (i % cols) * CW, 14 + (i // cols) * CH
    d.rounded_rectangle([x, y, x + CW - 12, y + CH - 12], 14, fill=(44, 37, 33))
    d.text((x + 14, y + 8), n.capitalize(), font=f, fill=(240, 232, 224))
    for k, kind in enumerate(K):
        im = Image.open(f'out/{n}/{kind}.png'); px, py = x + 12 + k * 110, y + 38
        b = im.resize((104, 104), Image.LANCZOS); s.paste(b, (px, py), b)
        if mark:
            h = sets[n][kind]; hx, hy = px + h[0] * 104 / 128, py + h[1] * 104 / 128
            d.line([hx - 6, hy, hx + 6, hy], fill=(0, 255, 255)); d.line([hx, hy - 6, hx, hy + 6], fill=(0, 255, 255))
    d.rounded_rectangle([x + 236, y + 150, x + CW - 22, y + CH - 20], 8, fill=(240, 240, 242))
    for j, (sx, size) in enumerate(((16, 32), (246, 32))):
        for k, kind in enumerate(K):
            im = Image.open(f'out/{n}/{kind}.png').resize((size, size), Image.LANCZOS); s.paste(im, (x + sx + k * 50, y + 155), im)
s.save(sys.argv[1]); print(s.size)
