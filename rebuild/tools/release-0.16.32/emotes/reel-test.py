"""reel-test.py <out.mp4>: the reel the engine's test plays (crates/engine/tests/media/reel.mp4): twenty pictures of 64 by 64, a second's worth, a red box that's all there
going to the right along the top and a green one that's half there standing at the bottom; under each picture how much of it there is."""
import sys, subprocess
import numpy as np
f = []
for i in range(20):
    a = np.zeros((128, 64, 3), np.uint8)
    x = min(4 * i, 48)
    a[8:24, x:x + 16] = (255, 0, 0)
    a[72:88, x:x + 16] = 255
    a[40:56, 48:64] = (0, 128, 0)
    a[104:120, 48:64] = 128
    f.append(a.tobytes())
subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', '64x128', '-r', '20', '-i', '-', '-vf', 'scale=out_range=pc:out_color_matrix=bt709:flags=accurate_rnd+full_chroma_int,format=yuvj420p',
                '-c:v', 'libx264', '-preset', 'veryslow', '-crf', '4', '-profile:v', 'high', '-bf', '0', '-g', '600', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'pc',
                '-movflags', '+faststart', sys.argv[1]], input=b''.join(f), check=True)
