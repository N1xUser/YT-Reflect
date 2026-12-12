use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::io::{BufWriter, Cursor, Stderr, Write};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

struct MeteredSystem;

#[global_allocator]
static ALLOCATOR: MeteredSystem = MeteredSystem;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static START: OnceLock<Instant> = OnceLock::new();

thread_local! {
    static FRAME_LOG: RefCell<BufWriter<Stderr>> =
        RefCell::new(BufWriter::with_capacity(8192, std::io::stderr()));
    static NEXT_DETAILS: Cell<u128> = const { Cell::new(0) };
}

fn grow(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for MeteredSystem {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            grow(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            grow(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, size) };
        if !new_ptr.is_null() {
            if size >= layout.size() {
                grow(size - layout.size());
            } else {
                LIVE.fetch_sub(layout.size() - size, Relaxed);
            }
        }
        new_ptr
    }
}

pub fn start() {
    START.set(Instant::now()).expect("profile started twice");
    let _ = std::thread::Builder::new()
        .name("yt-reflect-memory-profile".into())
        .spawn(|| {
            #[cfg(target_os = "windows")]
            let heap_summary = windows_heap::Sampler::new();
            #[cfg(target_os = "windows")]
            let mut sequence = 0;
            loop {
                eprintln!(
                    "heap,{},{},{}",
                    elapsed_us(),
                    LIVE.load(Relaxed),
                    PEAK.load(Relaxed)
                );
                #[cfg(target_os = "windows")]
                {
                    if sequence == 0
                        && let Some(sampler) = &heap_summary
                    {
                        sampler.sample();
                    }
                    sequence = (sequence + 1) % 3;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
}

#[cfg(target_os = "windows")]
mod windows_heap {
    use std::ffi::{c_char, c_void};

    type Handle = *mut c_void;
    type Summarize = unsafe extern "system" fn(Handle, u32, *mut Summary) -> i32;

    #[repr(C)]
    struct Summary {
        size: u32,
        allocated: usize,
        committed: usize,
        reserved: usize,
        max_reserved: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn GetProcAddress(module: Handle, name: *const c_char) -> *const c_void;
        fn GetProcessHeap() -> Handle;
    }

    pub struct Sampler {
        heap: Handle,
        summarize: Summarize,
    }

    impl Sampler {
        pub fn new() -> Option<Self> {
            let module_name = "kernel32.dll\0".encode_utf16().collect::<Vec<_>>();
            let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
            let heap = unsafe { GetProcessHeap() };
            if module.is_null() || heap.is_null() {
                return None;
            }
            let address = unsafe { GetProcAddress(module, c"HeapSummary".as_ptr()) };
            if address.is_null() {
                return None;
            }
            let summarize = unsafe { std::mem::transmute::<*const c_void, Summarize>(address) };
            Some(Self { heap, summarize })
        }

        pub fn sample(&self) {
            let mut summary = Summary {
                size: size_of::<Summary>() as u32,
                allocated: 0,
                committed: 0,
                reserved: 0,
                max_reserved: 0,
            };
            if unsafe { (self.summarize)(self.heap, 0, &mut summary) } != 0 {
                eprintln!(
                    "win_heap,{},{},{},{}",
                    super::elapsed_us(),
                    summary.allocated,
                    summary.committed,
                    summary.reserved
                );
            }
        }
    }
}

fn elapsed_us() -> u128 {
    START.get().expect("profile start").elapsed().as_micros()
}

pub fn frame_startup(kind: &str) {
    eprintln!("startup,{kind},{}", elapsed_us());
}

pub fn frame(duration: Duration, artwork: usize, thumbnail_count: usize) {
    let mut line = [0; 128];
    let mut cursor = Cursor::new(&mut line[..]);
    let result = writeln!(
        cursor,
        "frame,{},{},{artwork},{thumbnail_count}",
        elapsed_us(),
        duration.as_micros()
    );
    let len = cursor.position() as usize;
    FRAME_LOG.with_borrow_mut(|log| {
        if result.is_ok() {
            let _ = log.write_all(&line[..len]);
        }
    });
}

pub fn details_due() -> bool {
    NEXT_DETAILS.with(|next| {
        let now = elapsed_us();
        if now < next.get() {
            return false;
        }
        next.set(now + 3_000_000);
        true
    })
}

pub fn finish() {
    FRAME_LOG.with_borrow_mut(|log| {
        let _ = log.flush();
    });
    eprintln!(
        "heap,{},{},{}",
        elapsed_us(),
        LIVE.load(Relaxed),
        PEAK.load(Relaxed)
    );
}
