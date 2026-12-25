# The store's art as Pyr has it: pictures as WebP, films as short H.264 (cut so that each bursts 2.0 s in: 1.8 for a pack).
import subprocess,sys,os
import numpy as np
from PIL import Image
RAW='../raw/'; OUT='out/'
def black(im, foot=5):
    # (What's all but black round a thing is black: no square's seen where it's laid on black.)
    a=np.asarray(im.convert('RGB')).astype(np.float32)
    a=np.clip((a-foot)*(255/(255-foot)),0,255)
    return Image.fromarray(a.astype(np.uint8))
def pic(src,name,size,q=90,crop=None):
    im=Image.open(RAW+src).convert('RGB')
    if crop: im=im.crop(crop)
    im=black(im).resize(size,Image.LANCZOS)
    im.save(OUT+name+'.webp',quality=q,method=6); print(name,im.size,os.path.getsize(OUT+name+'.webp')//1024,'KB')
for i,s in enumerate(['chest1','chest2','chest3b']): pic(s+'.png',f'store-chest{i}',(900,900))
for i,s in enumerate(['pack1','pack2','pack3']): pic(s+'.png',f'store-pack{i}',(840,1120))
for i,s in enumerate(['chips1','chips','chips3']): pic(s+'.png',f'store-chips{i}',(720,720))
for i,s in enumerate(['luxpouch','luxcasket','luxvault']): pic(s+'.png',f'store-lux{i}',(720,720))
# The star by itself, see-through where it's dark (it's light: laid over anything dark it's as it was painted).
a=np.asarray(Image.open(RAW+'lux-a.png').convert('RGB').resize((512,512),Image.LANCZOS)).astype(np.float32)
a=np.clip((a-6)*(255/249),0,255)
al=a.max(2,keepdims=True); rgb=np.where(al>0,a*255/np.maximum(al,1),0)
im=Image.fromarray(np.concatenate([rgb,al],2).astype(np.uint8),'RGBA'); im.save(OUT+'store-star.webp',quality=90,method=6); print('star',os.path.getsize(OUT+'store-star.webp')//1024,'KB')
im=Image.open(RAW+'hall.png').convert('RGB').resize((1920,1080),Image.LANCZOS); im.save(OUT+'store-hall.webp',quality=84,method=6); print('hall',os.path.getsize(OUT+'store-hall.webp')//1024,'KB')
im=Image.open(RAW+'hero.png').convert('RGB').resize((1470,630),Image.LANCZOS); im.save(OUT+'store-hero.webp',quality=88,method=6); print('hero',os.path.getsize(OUT+'store-hero.webp')//1024,'KB')
CUT={'chest1':(2.88-2.0,'store-chest0'),'chest2':(2.67-2.0,'store-chest1'),'chest3':(3.0-2.0,'store-chest2'),'pack1':(3.38-1.8,'store-pack0'),'pack2':(3.08-1.8,'store-pack1'),'pack3':(3.54-1.8,'store-pack2')}
def film(src,name,ss,vf,crf):
    subprocess.run(['ffmpeg','-v','error','-y','-threads','2','-ss',f'{ss:.3f}','-i',f'{RAW}v-{src}.mp4','-an','-vf',vf,'-c:v','libx264','-threads','2','-preset','veryslow','-crf',str(crf),'-profile:v','high','-pix_fmt','yuv420p','-bf','2','-g','240','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-color_range','tv','-movflags','+faststart',OUT+name+'.mp4'],check=True)
    print(name,os.path.getsize(OUT+name+'.mp4')//1024,'KB')
if 'films' in sys.argv:
    # (As the pictures: what's all but black is black.)
    lv='curves=all=\'0/0 0.02/0 1/1\''
    for s,(ss,n) in CUT.items(): film(s,n,ss,('scale=896:896' if 'chest' in s else 'scale=768:1024')+':flags=lanczos,'+lv,25)
    film('hero','store-hero',0,'scale=1260:540:flags=lanczos',26)
    film('lux','store-lux',0,'scale=480:480:flags=lanczos,'+lv,24)
