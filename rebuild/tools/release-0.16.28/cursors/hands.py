# The hands of every set, big, to look at
from PIL import Image, ImageDraw, ImageFont
import os, sys
names = sys.argv[2:]; W = 300
f = ImageFont.truetype('C:/Windows/Fonts/segoeuib.ttf', 22)
s = Image.new('RGB', (W * len(names), 2 * W + 34), (38, 32, 28)); d = ImageDraw.Draw(s)
for i, n in enumerate(names):
    im = Image.open(f'back/{n}.png').convert('RGBA'); m = im.size[0] // 2
    for k, y in ((0, 34), (1, 34 + W)):
        c = im.crop((m, k * m, 2 * m, (k + 1) * m)).resize((W, W), Image.LANCZOS); s.paste(c, (i * W, y), c)
    d.text((i * W + 12, 4), n, font=f, fill=(255, 190, 110))
s.save(sys.argv[1]); print(s.size)
