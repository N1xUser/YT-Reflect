from pathlib import Path
from html import escape
import csv
import sys
from PIL import Image, ImageChops
import numpy as np

root = Path(__file__).resolve().parents[2] / "target/glass"
ref = root / sys.argv[1]
dst = root / sys.argv[2]
assert ref.parent == dst.parent == root
info = (dst / "resources.log").read_text(encoding="utf8").rsplit('AdapterInfo { name: "',1)[1]
device = escape(info.split('"',1)[0])
backend = escape(info.split("backend: ",1)[1].split(",",1)[0])
imgs=sorted(p.name for p in ref.glob('*.png'))
assert all(c.isalnum() or c in "-_" for c in ref.name+dst.name)
assert imgs==sorted(p.name for p in dst.glob('*.png')) and len(imgs)==110
def data(folder):
    result={}
    with (folder/'frames.csv').open() as f:
        for row in csv.DictReader(f):
            result.setdefault(row['scene'],[]).append(row)
    return result

a,b=data(ref),data(dst)
prefix = "" if ref.name == "base" else dst.name + "-"
rows=[]
with (root / (prefix + 'comparison.csv')).open('w',newline='') as f:
    out=csv.writer(f)
    out.writerow(['file','max_r','max_g','max_b','max_a'])
    for name in imgs:
        with Image.open(ref/name) as x, Image.open(dst/name) as y:
            delta=[v for _,v in ImageChops.difference(x,y).getextrema()]
        out.writerow([name,*delta])
        rows.append(f'<option value="{escape(name)}">{escape(name)} · Δ {max(delta)}</option>')

table=''
for scene,frames in a.items():
    if len(frames)<45:continue
    t1,t2=[np.array([float(r['us']) for r in records[10:]]) for records in (frames,b[scene])]
    m1,m2=np.median(t1),np.median(t2)
    v1,v2=[max(int(r['bytes']) for r in records)/1048576 for records in (frames,b[scene])]
    d1,d2=frames[-1]['draws'],b[scene][-1]['draws']
    table+=f'<tr><td>{scene}</td><td>{m1:.1f} → {m2:.1f}</td><td>{m1/m2:.2f}×</td><td>{np.percentile(t2,95):.1f}</td><td>{d1} → {d2}</td><td>{v1:.2f} → {v2:.2f}</td></tr>'
    print(scene,m1,m2,round(m1/m2,2),np.percentile(t2,95),v1,v2,round(100*(1-v2/v1),1))
page="""<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>YT Reflect · Comparación GPU</title>
<style>
body{max-width:1100px;margin:auto;padding:2vw;background:#101217;color:#f7f7fa;font:16px system-ui}
p{color:#bec7d4;line-height:1.5}h1{letter-spacing:-1px}table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
td,th{padding:.7em;text-align:right;border-bottom:1px solid #3d4555}td:first-child,th:first-child{text-align:left}td:nth-child(3),a{color:#8fddcd}
select{font:inherit;padding:.5em;background:#202532;color:white;max-width:100%}section{position:relative;margin-top:12px}img{width:100%;display:block}#after{position:absolute;inset:0;clip-path:inset(0 0 0 50%)}#line{position:absolute;top:0;bottom:0;left:50%;width:1px;background:white}input{width:100%;accent-color:#8fddcd}
</style><h1>Liquid Glass · Rendimiento y fidelidad</h1>
<p>DEVICE · BACKEND · 1280 × 820 · 35 muestras tras 10 de calentamiento. Medianas GPU por frame con reproducción simulada. El tiempo excluye la presentación y la lectura de capturas. La memoria incluye texturas propias sin swapchain.</p>
<div style="overflow:auto"><table><tr><th>Escena</th><th>GPU µs</th><th>Factor</th><th>p95 final µs</th><th>Draws</th><th>MiB</th></tr>TABLE</table></div>
<h2>Comparación de capturas</h2>
<p>Arrastra el control para comparar la referencia a la izquierda con el resultado a la derecha. Δ indica la diferencia máxima sobre 255.</p>
<select id="file">OPTIONS</select>
<section><img id="before" alt="Original"><img id="after" alt="Optimizado"><span id="line"></span></section>
<input type="range" value="50" aria-label="Posición de la división">
<p><a href="PREFIXcomparison.csv">Diferencias por canal</a> · <a href="REFERENCE/frames.csv">Tiempos originales</a> · <a href="DEST/frames.csv">Tiempos finales</a> · <a href="DEST/resources.log">Texturas</a></p>
<script>
const file=document.querySelector('select'),range=document.querySelector('input');
file.onchange=()=>{document.getElementById('before').src='REFERENCE/'+file.value;document.getElementById('after').src='DEST/'+file.value};
file.value='Home-44.png';file.onchange();
range.oninput=()=>{document.getElementById('after').style.clipPath='inset(0 0 0 '+range.value+'%)';document.getElementById('line').style.left=range.value+'%'};
</script></html>"""
(root / (prefix + 'index.html')).write_text(page.replace('PREFIX', prefix).replace('TABLE',table).replace('OPTIONS',''.join(rows)).replace('DEST',escape(dst.name)).replace('REFERENCE',escape(ref.name)).replace('DEVICE',device).replace('BACKEND',backend),'utf8')
