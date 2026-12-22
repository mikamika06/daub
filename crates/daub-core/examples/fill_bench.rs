use daub_core::Canvas;
use daub_core::color::{BLACK, WHITE, rgb};
use daub_core::fill::flood_fill;
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn bench(name: &str, runs: usize, setup: impl Fn() -> Canvas, tolerance: u8) {
    let mut times = Vec::new();
    let mut area = 0;
    for i in 0..runs {
        let mut cv = setup();
        let c = if i % 2 == 0 { rgb(255, 0, 0) } else { rgb(0, 0, 255) };
        let t = Instant::now();
        let r = flood_fill(&mut cv, 1, 1, c, tolerance);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        area = cv.pixels().iter().filter(|p| **p == c).count();
        assert!(r.is_some());
    }
    let mp = area as f64 / 1e6;
    let m = median(times.clone());
    let best = times.iter().cloned().fold(f64::MAX, f64::min);
    println!("{name}: {mp:.2} Mpx filled, median {m:.1} ms, best {best:.1} ms, {:.0} Mpx/s", mp / (m / 1000.0));
}

fn main() {
    let (w, h) = (3840, 2160);
    let runs = 15;
    bench("4K blank canvas, exact fill", runs, || Canvas::new(w, h, WHITE), 0);
    bench("4K blank canvas, tolerance 24", runs, || Canvas::new(w, h, WHITE), 24);
    let maze = || {
        let mut cv = Canvas::new(w, h, WHITE);
        let mut s = 0x9e3779b97f4a7c15u64;
        for y in (0..h).step_by(8) {
            for x in (0..w).step_by(8) {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                if s % 3 == 0 {
                    cv.fill_rect(daub_core::Rect::xywh(x + 2, y + 2, 4, 4), BLACK);
                }
            }
        }
        for y in (16..h).step_by(64) {
            cv.fill_rect(daub_core::Rect::xywh(0, y, w - 40, 2), BLACK);
            cv.fill_rect(daub_core::Rect::xywh(40, y + 32, w - 40, 2), BLACK);
        }
        cv
    };
    bench("4K serpentine maze with 1/3 of cells blocked, exact fill", runs, maze, 0);
    bench("4K serpentine maze with 1/3 of cells blocked, tolerance 24", runs, maze, 24);
}
