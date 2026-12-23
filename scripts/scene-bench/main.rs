//! Applied to two generated scene modules by run.py. Keep timed loops free of formatting and I/O.
#![allow(dead_code, unused_imports)]
use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    ops::{Add, Sub},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

mod baseline;
mod bounds_tree;
mod candidate;

// Layout shims for native payloads. The actual clipping, tree and scheduler methods come from Haven.
#[repr(transparent)]
#[derive(Clone, Copy, Default, Debug, PartialEq, PartialOrd)]
struct ScaledPixels(f32);
trait Half {}
impl Half for ScaledPixels {}
impl Add for ScaledPixels {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}
impl Sub for ScaledPixels {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
#[repr(C)]
struct Point<T> {
    x: T,
    y: T,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
#[repr(C)]
struct Size<T> {
    width: T,
    height: T,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
#[repr(C)]
struct Bounds<T> {
    origin: Point<T>,
    size: Size<T>,
}
#[derive(Clone, Debug, Default)]
#[repr(C)]
struct ContentMask<T> {
    bounds: Bounds<T>,
}
include!("geometry.rs");
type Hsla = [f32; 4];
type Background = [u32; 18]; // 2 tags, solid HSLA, angle, 2 stops, alignment
type Edges<T> = [T; 4];
type Corners<T> = [T; 4];
type Pixels = f32;
type Radians = f32;
fn point() {}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AtlasTextureId {
    index: u32,
    kind: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TileId(u32);
#[repr(C)]
#[derive(Clone, Debug)]
struct AtlasTile {
    texture_id: AtlasTextureId,
    tile_id: TileId,
    padding: u32,
    bounds: [i32; 4],
}

struct Meter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
// SAFETY: System owns every allocation. Counters never dereference or modify the returned data.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            LIVE.fetch_add(l.size(), Relaxed);
            ALLOCS.fetch_add(1, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) };
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            LIVE.fetch_add(n.wrapping_sub(l.size()), Relaxed);
            ALLOCS.fetch_add(1, Relaxed);
        }
        q
    }
}

type Rect = Bounds<ScaledPixels>;
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Bounds {
        origin: Point {
            x: ScaledPixels(x),
            y: ScaledPixels(y),
        },
        size: Size {
            width: ScaledPixels(w),
            height: ScaledPixels(h),
        },
    }
}
fn clip() -> ContentMask<ScaledPixels> {
    ContentMask {
        bounds: rect(0., 0., 1240., 780.),
    }
}
#[derive(Clone, Copy)]
enum Cmd {
    Begin(Rect),
    End,
    Quad(Rect),
    Glyph(Rect, u32, u32),
    Image(Rect, u32, u32),
}
fn tile(id: u32, index: u32, kind: u32) -> AtlasTile {
    AtlasTile {
        texture_id: AtlasTextureId { index, kind },
        tile_id: TileId(id),
        padding: 0,
        bounds: [0; 4],
    }
}

fn label(scene: &mut Vec<Cmd>, x: f32, y: f32, text: &str) {
    scene.push(Cmd::Begin(rect(x, y, text.len() as f32 * 7., 16.)));
    for (i, ch) in text.bytes().enumerate() {
        if ch != b' ' {
            scene.push(Cmd::Glyph(
                rect(x + i as f32 * 7., y, 8., 15.),
                ch as u32,
                0,
            ));
        }
    }
    scene.push(Cmd::End);
}
fn chrome() -> Vec<Cmd> {
    let mut v = vec![
        Cmd::Quad(rect(0., 0., 1240., 780.)),
        Cmd::Quad(rect(214., 8., 1018., 764.)),
    ];
    for (i, name) in [
        "Favorites",
        "Home",
        "Desktop",
        "Documents",
        "Downloads",
        "Music",
        "Pictures",
        "Projects",
        "Locations",
        "Macintosh HD",
        "Backup",
        "Tags",
        "Personal",
        "Work",
    ]
    .iter()
    .enumerate()
    {
        let y = i as f32 * 28. + 55.;
        if i == 7 {
            v.push(Cmd::Quad(rect(12., y - 4., 190., 24.)));
        }
        v.push(Cmd::Glyph(rect(22., y, 16., 16.), i as u32 + 200, 0));
        label(&mut v, 48., y, name);
    }
    for i in 0..8 {
        v.push(Cmd::Glyph(
            rect(228. + i as f32 * 29., 22., 16., 16.),
            320 + i,
            0,
        ));
    }
    label(&mut v, 515., 22., "Users / developer / Projects");
    v
}
fn list() -> Vec<Cmd> {
    let mut v = chrome();
    for (x, title) in [
        (263., "Name"),
        (690., "Date Modified"),
        (922., "Size"),
        (1060., "Kind"),
    ] {
        label(&mut v, x, 62., title);
    }
    for i in 0..28 {
        let y = i as f32 * 25. + 89.;
        if i % 2 == 0 || i == 3 {
            v.push(Cmd::Quad(rect(220., y - 4., 1006., 25.)));
        }
        v.push(Cmd::Image(rect(235., y, 16., 16.), i % 8, 0));
        label(&mut v, 263., y, &format!("project-notes-{i:02}.md"));
        label(&mut v, 690., y, "Dec 22, 2026 12:44");
        label(&mut v, 922., y, "318 KB");
        label(&mut v, 1060., y, "Markdown");
    }
    v
}
fn grid() -> Vec<Cmd> {
    let mut v = chrome();
    for i in 0..48 {
        let x = 234. + (i % 8) as f32 * 122.;
        let y = 65. + (i / 8) as f32 * 118.;
        if i == 4 {
            v.push(Cmd::Quad(rect(x, y, 118., 114.)));
        }
        v.push(Cmd::Image(rect(x + 22., y + 5., 72., 72.), i % 16, i / 16));
        label(&mut v, x + 9., y + 83., &format!("frame-{i:04}.png"));
    }
    v
}
fn overlay() -> Vec<Cmd> {
    let mut v = list();
    v.push(Cmd::Quad(rect(0., 0., 1240., 780.)));
    v.push(Cmd::Quad(rect(358., 120., 524., 370.)));
    for i in 0..10 {
        let y = 140. + i as f32 * 34.;
        if i == 0 {
            v.push(Cmd::Quad(rect(368., y - 4., 500., 30.)));
        }
        label(&mut v, 395., y, "Open selected item");
    }
    v
}

fn tooltip() -> Vec<Cmd> {
    let mut v = vec![Cmd::Quad(rect(190., 80., 150., 30.))];
    label(&mut v, 200., 87., "Open in new tab");
    v
}

// Exercise clipping, nested layers, high atlas IDs, texture splits and ties in one stream.
fn mixed() -> Vec<Cmd> {
    let mut v = list();
    v.push(Cmd::Begin(rect(940., 80., 300., 270.)));
    v.push(Cmd::Quad(rect(940., 80., 320., 270.)));
    label(&mut v, 968., 98., "Search results");
    v.push(Cmd::End);
    v.push(Cmd::Quad(rect(-50., 0., 15., 15.)));
    for cmd in &mut v {
        if let Cmd::Glyph(_, id, tex) = cmd {
            *tex = *id % 2;
            *id = id.wrapping_mul(0x9e3779b9);
        }
    }
    v
}

trait Engine: Default {
    fn record(&mut self, input: &[Cmd]);
    fn replay_frame(&mut self, source: &Self);
    fn consume(&self) -> usize;
    fn verify(&self) -> Vec<String>;
}
macro_rules! engine {
    ($m:ident) => {
        impl Engine for $m::Scene {
            fn record(&mut self, input: &[Cmd]) {
                use $m::*;
                self.clear();
                for (ix, &cmd) in input.iter().enumerate() {
                    let pad = ix as u32;
                    match cmd {
                        Cmd::Begin(r) => self.push_layer(r),
                        Cmd::End => self.pop_layer(),
                        Cmd::Quad(bounds) => self.insert_primitive(Quad {
                            bounds,
                            content_mask: clip(),
                            border_color: [ix as f32; 4],
                            ..Default::default()
                        }),
                        Cmd::Glyph(bounds, id, tex) => self.insert_primitive(MonochromeSprite {
                            order: 0,
                            pad,
                            bounds,
                            content_mask: clip(),
                            color: [0.; 4],
                            tile: tile(id, tex, 0),
                            transformation: TransformationMatrix {
                                rotation_scale: [[1., 0.], [0., 1.]],
                                translation: [0.; 2],
                            },
                        }),
                        Cmd::Image(bounds, id, tex) => self.insert_primitive(PolychromeSprite {
                            order: 0,
                            pad,
                            grayscale: false,
                            opacity: 1.,
                            bounds,
                            content_mask: clip(),
                            corner_radii: Default::default(),
                            tile: tile(id, tex, 1),
                        }),
                    }
                }
                self.finish();
            }
            fn replay_frame(&mut self, source: &Self) {
                self.clear();
                self.replay(0..source.len(), source);
                self.finish();
            }
            fn consume(&self) -> usize {
                let mut count = 0;
                for batch in self.batches() {
                    black_box(batch);
                    count += 1;
                }
                count
            }
            fn verify(&self) -> Vec<String> {
                // Includes the depth, texture, complete payloads, and submission IDs in pad or border_color.
                self.batches().map(|b| format!("{b:?}")).collect()
            }
        }
    };
}
engine!(baseline);
engine!(candidate);

fn prepare<S: Engine>(cmds: &[Cmd]) -> (S, S, usize) {
    let before = LIVE.load(Relaxed);
    let mut source = S::default();
    source.record(cmds);
    let retained = LIVE.load(Relaxed) - before;
    let mut out = S::default();
    out.replay_frame(&source);
    (source, out, retained)
}
fn cpu_time_ns() -> u64 {
    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock: i32) -> u64;
    }
    // SAFETY: Darwin's CLOCK_THREAD_CPUTIME_ID is 16. No pointer arguments.
    unsafe { clock_gettime_nsec_np(16) }
}

fn median(samples: &mut [f64]) -> f64 {
    samples.sort_by(f64::total_cmp);
    (samples[(samples.len() - 1) / 2] + samples[samples.len() / 2]) * 0.5
}

fn timed<S: Engine>(target: &mut S, source: &S, cmds: &[Cmd], times: usize, replay: bool) -> f64 {
    let start = cpu_time_ns();
    for _ in 0..times {
        if replay {
            target.replay_frame(black_box(source));
        } else {
            target.record(black_box(cmds));
        }
        black_box(target.consume());
        black_box(&*target);
    }
    (cpu_time_ns() - start) as f64 / 1000.0 / times as f64
}
fn compare(name: &str, cmds: Vec<Cmd>, samples: usize, times: usize) {
    let (old, mut a, ma) = prepare::<baseline::Scene>(&cmds);
    let (new, mut b, mb) = prepare::<candidate::Scene>(&cmds);
    assert_eq!(old.len(), new.len());
    let expected = old.verify();
    for other in [a.verify(), new.verify(), b.verify()] {
        assert_eq!(other.len(), expected.len());
        for (i, (left, right)) in expected.iter().zip(other.iter()).enumerate() {
            assert!(left == right, "{name} batch {i} mismatch");
        }
    }
    let allocs = ALLOCS.load(Relaxed);
    a.replay_frame(&old);
    black_box(a.consume());
    let aa = ALLOCS.load(Relaxed);
    b.replay_frame(&new);
    black_box(b.consume());
    let ab = ALLOCS.load(Relaxed);
    println!(
        "{name:9} commands={} batches={} retained_bytes={ma}/{mb} warm_replay_allocs={}/{} verified",
        old.len(),
        expected.len(),
        aa - allocs,
        ab - aa
    );
    for replay in [false, true] {
        let mut x = vec![];
        let mut y = vec![];
        timed(&mut a, &old, &cmds, 8, replay);
        timed(&mut b, &new, &cmds, 8, replay);
        for i in 0..samples {
            if i % 2 == 0 {
                x.push(timed(&mut a, &old, &cmds, times, replay));
                y.push(timed(&mut b, &new, &cmds, times, replay));
            } else {
                y.push(timed(&mut b, &new, &cmds, times, replay));
                x.push(timed(&mut a, &old, &cmds, times, replay));
            }
        }
        let (x, y) = (median(&mut x), median(&mut y));
        println!(
            "  {:7} median_cpu_us={x:.3}/{y:.3} ratio={:.2}x",
            if replay { "replay" } else { "record" },
            x / y
        );
    }
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let samples = args[1].parse().unwrap();
    let times = args[2].parse().unwrap();
    println!("All pairs are GPUI/Hemlock. Ratios above 1 favor Hemlock.");
    compare("list", list(), samples, times);
    compare("grid", grid(), samples, times);
    compare("palette", overlay(), samples, times);
    compare("tooltip", tooltip(), samples, times);
    compare("mixed", mixed(), samples, times);
}
