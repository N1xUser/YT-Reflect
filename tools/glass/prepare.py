import shutil
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
lab = root / "target/glass-lab"
lab.mkdir(parents=True, exist_ok=True)
for folder in ["apps", "crates", "vendor"]:
    shutil.copytree(root / folder, lab / folder, dirs_exist_ok=True, ignore=shutil.ignore_patterns("target", ".git"))
for file in ["Cargo.lock", "Cargo.toml"]:
    shutil.copy2(root / file, lab / file)
src = lab / "crates/yt-reflect-ui/src"
original = "original" in sys.argv
if original:
    for path in (root / "crates/yt-reflect-ui/src").iterdir():
        if path.suffix in (".rs", ".wgsl"):
            obj = "21d6c68:" + path.relative_to(root).as_posix()
            (src / path.name).write_bytes(subprocess.check_output(["git", "show", obj], cwd=root))
gpu = src / "gpu.rs"
code = gpu.read_text("utf8")

def inject(before, after):
    global code
    assert before in code, before
    code = code.replace(before, after)

if original:
    inject("force_fallback_adapter: false", 'force_fallback_adapter: std::env::var_os("GLASS_TEST_CPU").is_some()')
else:
    inject("for adapter in adapters {", """for adapter in adapters {
        eprintln!("candidate {:?}", adapter.get_info());
        if std::env::var_os("GLASS_TEST_CPU").is_some() && adapter.get_info().device_type != wgpu::DeviceType::Cpu {
            continue;
        }""")
inject("let scene_layout = device.create_bind_group_layout", """eprintln!("device {:?}",device.adapter_info());
        let scene_layout = device.create_bind_group_layout""")

if "limit2048" in sys.argv:
    inject("required_limits: limits,", "required_limits: wgpu::Limits { max_texture_dimension_2d: 2048, ..limits },")

if "idle" in sys.argv:
    inject("pass.draw(", 'eprintln!("draw"); pass.draw(')
    gpu.write_text(code, "utf8")
    main = lab / "apps/yt-reflect-desktop/src/main.rs"
    manifest = main.parents[1] / 'Cargo.toml'
    manifest.write_text(manifest.read_text('utf8').replace('yt-reflect-desktop','glass-idle'), 'utf8')
    code = main.read_text("utf8").split(chr(10), 1)[1]
    inject("if self.smoke {\n                    println!(\n                        \"First {APP_NAME} WGPU", 'eprintln!("present"); if false {\n                    println!(\n                        "First {APP_NAME} WGPU')
    inject("|| self.smoke\n            || self.mood_bench.active;", "|| self.mood_bench.active;")
    inject("fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {", """fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        static STEP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = (self.started.elapsed().as_secs()/3).min(4);
        if STEP.swap(n,std::sync::atomic::Ordering::Relaxed) != n {
            eprintln!("phase {n} ready={} hidden={}", self.renderer.is_some(), self.hidden);
            let window=self.window.as_ref().unwrap();
            match n {
                2 => window.set_minimized(true),
                3 => { window.set_visible(false); self.hide_window(); }
                4 => {event_loop.exit(); return;}
                _ => {}
            }
        }""")
    inject("let mut wake = next_deadline;", "let mut wake = Some(next_deadline.unwrap_or(self.started + Duration::from_secs(3*(n+1))).min(self.started + Duration::from_secs(3*(n+1))));")
    inject("if self.smoke && self.started.elapsed()", "if false && self.started.elapsed()")
    main.write_text(code, "utf8")
    sys.exit()



inject('label: Some("YT-Reflect graphics"),', '''label: Some("YT-Reflect graphics"),
    required_features: adapter.features() & if adapter.get_info().device_type == wgpu::DeviceType::Cpu {wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS} else {wgpu::Features::TIMESTAMP_QUERY},''')
inject('config.desired_maximum_frame_latency = 1;', '''config.desired_maximum_frame_latency = 1;
eprintln!("{:?} {:?} {:?}", adapter.get_info(),config.format,device.features());''')
a = code.index("        if !self.configured {")
b = code.index("        let width = self.config.width;", a)
code = code[:a] + """        let surface = OUTPUT.get().unwrap();
        PASSES.with_borrow_mut(Vec::clear);
        DRAWS.set(0);
""" + code[b:]
inject("surface.texture.create_view", "surface.create_view")
inject("self.window.pre_present_notify();\n        surface.present();", "")
inject('label: Some("YT-Reflect surface"),', '''label: Some("YT-Reflect surface"),
timestamp_writes: timestamp(target),''')
inject("pass.draw(", "DRAWS.set(DRAWS.get()+1); pass.draw(")
if not original:
    inject("render.copy_texture_to_texture(", """let pair = timestamp(&surface_view);
                if let Some(p) = &pair {render.write_timestamp(p.query_set,p.beginning_of_pass_write_index.unwrap());}
                render.copy_texture_to_texture(""")
    inject("extent(width, height),\n                );", """extent(width, height),
                );
                if let Some(p) = pair {render.write_timestamp(p.query_set,p.end_of_pass_write_index.unwrap());}""")
inject("self.staging.finish();", """if let Some(q) = QUERY.get() {
let n = PASSES.with_borrow(|p|p.len() as u32)*2;
let tmp = RESOLVE.get().unwrap();
render.resolve_query_set(q,0..n,tmp,0);
render.copy_buffer_to_buffer(tmp,0,READ.get().unwrap(),0,n as u64*8);
}
self.staging.finish();""")
inject("device.create_texture(&wgpu::TextureDescriptor {", "let tex=device.create_texture(&wgpu::TextureDescriptor {")
inject("view_formats: &[],\n    })", """view_formats: &[],
    });
    register(&tex,label);
    tex""")
measure = Path(__file__).with_name("measure.rs").read_text("utf8")
if original:
    start = measure.index("    if let Some(scaled)")
    stop = measure.index("    if let Some(f) = &r.wallpaper_filter")
    measure = measure[:start] + """    textures.push(r.targets.glass_color.texture());
    textures.extend(r.targets.blur[..3].iter().map(TextureView::texture));
""" + measure[stop:]
gpu.write_text(code + measure, "utf8")
with (src / "lib.rs").open('a',encoding="utf8") as lib:
    lib.write("\npub use gpu::measure;\n")
(src / "main.rs").write_text("fn main(){yt_reflect_ui::measure()}\n", "utf8")
