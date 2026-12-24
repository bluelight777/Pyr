# The sets into the app: assets/cursors/<set>/*.webp, the chooser's sheet (six across: an arrow and a hand each), and their
# lines for cursor_sets.rs
import json, os, shutil
from PIL import Image
A = 'C:/Users/mikej/Pyr/crates/app/assets/cursors'
ORDER = 'fire midnight crystal chrome gold neon aurora galaxy ice lava storm emerald ruby obsidian slime sakura knight dragon wizard bones cat steampunk candy pixel'.split()
K = ['normal', 'pointing', 'typing', 'dragging']
sets = json.load(open('sets.json'))
if os.path.isdir(A): shutil.rmtree(A)
P = 96
sheet = Image.new('RGBA', (6 * 2 * P, 4 * P), (0, 0, 0, 0))
total = 0
for i, n in enumerate(ORDER):
    x, y = (i % 6) * 2 * P, (i // 6) * P
    if n == 'pixel':
        src = [f'C:/Users/mikej/Pyr/skins/pixel-cursors/cursors/{k}.png' for k in K[:2]]
        for j, f in enumerate(src): sheet.paste(Image.open(f).convert('RGBA').resize((P, P), Image.NEAREST), (x + j * P, y))
        continue
    os.makedirs(f'{A}/{n}')
    for k in K:
        shutil.copyfile(f'out/{n}/{k}.webp', f'{A}/{n}/{k}.webp'); total += os.path.getsize(f'{A}/{n}/{k}.webp')
    for j, k in enumerate(K[:2]): sheet.paste(Image.open(f'out/{n}/{k}.png').resize((P, P), Image.LANCZOS), (x + j * P, y))
sheet.save(f'{A}/all.webp', quality=88, alpha_quality=95, method=6)
print('pictures', total, 'sheet', os.path.getsize(f'{A}/all.webp'))
for n in ORDER:
    if n != 'pixel':
        at = sets[n]; print(f'    painted!("{n}", "{n.capitalize()}", {[at[k] for k in K]}),')
