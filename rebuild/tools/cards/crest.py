# crest.py: each ace's emblem as a fine engraving, printed pale behind the number cards' suit -> crest/<suit>.png (alpha only, white)
import numpy as np, os
from PIL import Image, ImageFilter
D="C:/Users/mikej/pyr-lab/cards29/"; os.makedirs(D+"crest",exist_ok=True)
for s in "hdsc":
    m=Image.open(D+f"raw/a{s}.png").convert("RGBA"); m=m.crop(m.getchannel("A").point(lambda v:255 if v>20 else 0).getbbox())
    k=1100/m.height; m=m.resize((round(m.width*k),1100),Image.LANCZOS)
    a=np.asarray(m.getchannel("A"),np.float32)/255; g=np.asarray(m.convert("L"),np.float32)/255*a+0.62*(1-a)
    b=lambda r: np.asarray(Image.fromarray((np.clip(g,0,1)*255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)),np.float32)/255
    # its lines: darker than what's round them, at two widths; and a little of its shade
    line=np.clip((b(5.0)-b(1.3))*7.0,0,1)*0.75+np.clip((b(14.0)-b(3.0))*3.0,0,1)*0.35
    edge=np.asarray(Image.fromarray((a*255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.5)),np.float32)/255
    rim=np.clip(1-np.abs(edge-0.5)*2.4,0,1)
    v=np.clip(line+0.55*rim+0.10*(1-g),0,1)*np.clip(a*1.4,0,1)
    out=np.zeros(v.shape+(4,),np.uint8); out[...,:3]=255; out[...,3]=(v*255).astype(np.uint8); Image.fromarray(out,"RGBA").save(D+f"crest/{s}.png"); print(s,m.size)
