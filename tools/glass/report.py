import csv
import sys
from collections import defaultdict
from pathlib import Path
import numpy as np
from PIL import Image

def report(folder):
    rows = defaultdict(list)
    with (folder / 'frames.csv').open() as f:
        for row in csv.DictReader(f):
            rows[row['scene']].append(row)
    for scene, frames in rows.items():
        if len(frames) < 10:
            continue
        times = defaultdict(list)
        for frame in frames[10:]:
            times['us'].append(float(frame['us']))
            if 'cpu' in frame:
                times['cpu'].append(float(frame['cpu']))
            times['draws'].append(int(frame['draws']))
            passes = defaultdict(float)
            for entry in frame['passes'].split('|'):
                if '=' in entry:
                    label, us = entry.split('=')
                    passes[label] += float(us)
            for label, us in passes.items():
                times[label].append(us)
        print(scene, round(max(int(f['bytes']) for f in frames) / 1048576, 3), "MiB", "p95",round(np.percentile(times['us'],95),2),"mean",round(np.mean(times['us']),2), {k:float(round(np.median(v),2)) for k,v in times.items()})

base, current = [Path(arg) for arg in sys.argv[1:]]
report(current)
files = sorted(p.name for p in base.glob('*.png'))
assert files and files == sorted(p.name for p in current.glob('*.png'))
worst = np.zeros(4,dtype=int)
count = 0
for file in files:
    if (base / file).read_bytes() == (current / file).read_bytes():
        continue
    a,b = [np.asarray(Image.open(folder / file),dtype=np.int16) for folder in [base,current]]
    assert a.shape == b.shape == (820,1280,4)
    diff = np.abs(a-b)
    worst = np.maximum(worst,diff.max(axis=(0,1)))
    if diff.max() > 2:
        count += (diff.max(axis=2)>2).sum()
        print(file, diff.max())
print(len(files), 'PNG, max RGBA', worst, 'pixels > 2', count)
sys.exit(int(count>0))
