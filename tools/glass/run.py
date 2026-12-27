from pathlib import Path
import sys
import subprocess

out = Path('target/glass') / sys.argv[1]
out.mkdir(parents=True,exist_ok=False)
with (out/'frames.csv').open('wb') as csv, (out/'resources.log').open('wb') as log:
    subprocess.run([Path('target/debug/yt-reflect-ui.exe').resolve(),out],stdout=csv,stderr=log,check=True)

from PIL import Image
for raw in out.glob('*.png.raw'):
    Image.frombytes('RGBA',(1280,820),raw.read_bytes()).save(raw.with_suffix(''),compress_level=1)
    raw.unlink()
