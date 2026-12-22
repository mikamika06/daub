use crate::canvas::{Canvas, Rect};
use crate::color::{Rgba, near};

pub fn flood_fill(cv: &mut Canvas, x: i32, y: i32, c: Rgba, tolerance: u8) -> Option<Rect> {
    if !cv.in_bounds(x, y) {
        return None;
    }
    let target = cv.at(x, y);
    let (w, h) = (cv.width() as usize, cv.height() as usize);
    let mut bb = (usize::MAX, usize::MAX, 0usize, 0usize);
    let px = cv.px_unmarked();
    let mut stack: Vec<(usize, usize)> = vec![(x as usize, y as usize)];
    if tolerance == 0 {
        if target == c {
            return None;
        }
        while let Some((sx, sy)) = stack.pop() {
            let row = sy * w;
            if px[row + sx] != target {
                continue;
            }
            let mut l = sx;
            while l > 0 && px[row + l - 1] == target {
                l -= 1;
            }
            let mut r = sx;
            while r + 1 < w && px[row + r + 1] == target {
                r += 1;
            }
            px[row + l..=row + r].fill(c);
            bb = (bb.0.min(l), bb.1.min(sy), bb.2.max(r), bb.3.max(sy));
            for ny in [sy.wrapping_sub(1), sy + 1] {
                if ny >= h {
                    continue;
                }
                let nrow = ny * w;
                let mut i = l;
                while i <= r {
                    if px[nrow + i] == target {
                        stack.push((i, ny));
                        while i <= r && px[nrow + i] == target {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
    } else {
        let mut seen = vec![false; w * h];
        let ok = |px: &[Rgba], seen: &[bool], i: usize| !seen[i] && near(px[i], target, tolerance);
        while let Some((sx, sy)) = stack.pop() {
            let row = sy * w;
            if !ok(px, &seen, row + sx) {
                continue;
            }
            let mut l = sx;
            while l > 0 && ok(px, &seen, row + l - 1) {
                l -= 1;
            }
            let mut r = sx;
            while r + 1 < w && ok(px, &seen, row + r + 1) {
                r += 1;
            }
            px[row + l..=row + r].fill(c);
            seen[row + l..=row + r].fill(true);
            bb = (bb.0.min(l), bb.1.min(sy), bb.2.max(r), bb.3.max(sy));
            for ny in [sy.wrapping_sub(1), sy + 1] {
                if ny >= h {
                    continue;
                }
                let nrow = ny * w;
                let mut i = l;
                while i <= r {
                    if ok(px, &seen, nrow + i) {
                        stack.push((i, ny));
                        while i <= r && ok(px, &seen, nrow + i) {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
    }
    if bb.0 == usize::MAX {
        return None;
    }
    let r = Rect::new(bb.0 as i32, bb.1 as i32, bb.2 as i32 + 1, bb.3 as i32 + 1);
    cv.mark(r);
    Some(r)
}
