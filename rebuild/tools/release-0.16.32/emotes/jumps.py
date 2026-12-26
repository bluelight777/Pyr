"""jumps.py <act>...: where a loop jumps: how far each picture is from the one before it, against those round it."""
import sys, os
import numpy as np
from PIL import Image
R=os.path.dirname(os.path.abspath(__file__)).replace('\\','/')+'/out/'
def load(act):
    out=[]
    for i in range(192):
        a=np.asarray(Image.open(f'{R}{act}/{i:03d}.png').convert('RGBA').resize((128,128),Image.BILINEAR)).astype(np.float32)/255
        a[...,:3]*=a[...,3:]; out.append(a)
    return np.stack(out)
for act in sys.argv[1:]:
    a=load(act)
    d=np.abs(a-np.roll(a,1,0)).mean((1,2,3))*255
    w=np.stack([np.roll(d,k) for k in range(-4,5) if k!=0])
    r=d/(np.median(w,0)+0.25)
    top=np.argsort(-r)[:8]
    print(f'{act:10s} usual {np.median(d):.2f} most {d.max():.2f} still {int((d<0.02).sum())} seam {d[0]:.2f}  jumps:',' '.join(f'{i}:{d[i]:.1f}(x{r[i]:.1f})' for i in sorted(top) if r[i]>2.2))
