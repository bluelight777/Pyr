"""bad.py [act ...]: pictures that came out wrong: the fire black (the graphics card lost its colours for a moment, with several of these running beside each other), or
nothing there. Prints 'act 153,154,...' for each loop that has any."""
import sys, os
import numpy as np
from PIL import Image
R=os.path.dirname(os.path.abspath(__file__)).replace('\\','/')+'/out/'
acts=sys.argv[1:] or sorted(f for f in os.listdir(R) if os.path.isdir(R+f))
for act in acts:
    bad=[]
    for i in range(192):
        p=f'{R}{act}/{i:03d}.png'
        if not os.path.exists(p): bad.append(i); continue
        a=np.asarray(Image.open(p).convert('RGBA'))
        there=a[...,3]>250
        # (as black as can be: nothing that's lit is, however dark it's painted)
        black=(a[...,:3].max(-1)<=1)&there
        if there.mean()<0.02 or black.sum()>40: bad.append(i)
    if bad: print(act, ','.join(map(str,bad)))
