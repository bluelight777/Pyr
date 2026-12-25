# The three new card backs: cut to the card itself, 480 by 679 as the others are.
from PIL import Image
import numpy as np
R=r'C:\Users\mikej\pyr-lab\casino-store\raw\backs\\'; O=r'C:\Users\mikej\pyr-lab\store\pyr\crates\app\assets\cards\\'
def rect(im,least):
    a=np.asarray(im.convert('RGB')).astype(int).max(2)
    c=(a>least).mean(0); r=(a>least).mean(1)
    xs=np.where(c>0.30)[0]; ys=np.where(r>0.30)[0]
    return xs[0],ys[0],xs[-1]+1,ys[-1]+1
for n,least,inset in [('crown',60,3),('prism',28,None),('phoenix',14,4)]:
    im=Image.open(R+n+'.png').convert('RGB')
    x0,y0,x1,y1=rect(im,least); print(n,(x0,y0,x1,y1),(x1-x0)/(y1-y0))
    if n=='prism':
        # (Its silver frame's the edge: the indigo round it's outside of the painting.)
        a=np.asarray(im).astype(int).max(2)
        col=(a>110).mean(0); row=(a>110).mean(1)
        xs=np.where(col>0.55)[0]; ys=np.where(row>0.55)[0]; x0,x1,y0,y1=xs[0]-6,xs[-1]+7,ys[0]-6,ys[-1]+7; inset=0
        print('   its frame',(x0,y0,x1,y1),(x1-x0)/(y1-y0))
    im=im.crop((x0+inset,y0+inset,x1-inset,y1-inset))
    im=im.resize((480,679),Image.LANCZOS)
    im.save(O+f'back-{n}.webp',quality=90,method=6)
    im.save(r'C:\Users\mikej\pyr-lab\casino-store\work\\'+f'back-{n}.png')
s=Image.new('RGB',(3*490+10,699),(235,235,235))
for i,n in enumerate(['crown','prism','phoenix']): s.paste(Image.open(r'C:\Users\mikej\pyr-lab\casino-store\work\\'+f'back-{n}.png'),(10+490*i,10))
s.save(r'C:\Users\mikej\pyr-lab\casino-store\work\backs-cut.png')
