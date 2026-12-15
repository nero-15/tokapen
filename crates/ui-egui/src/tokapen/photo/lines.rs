//! Reduce texture before tracing, retain chromatic edges and close small breaks.
fn neighbours(i: usize, w: usize, n: usize) -> [usize; 9] {
    let x = i % w;
    let l = i - usize::from(x > 0);
    let r = i + usize::from(x + 1 < w);
    let up = if i >= w { w } else { 0 };
    let down = if i + w < n { w } else { 0 };
    [l - up, i - up, r - up, l, i, r, l + down, i + down, r + down]
}

pub(super) fn trace(pixels: &mut [[f32; 4]], w: usize, h: usize) {
    let n = w * h;
    let mut smooth = vec![[0.; 3]; n];
    for (i, rgb) in smooth.iter_mut().enumerate() {
        let [a, b, c, d, e, f, g, h, k] = neighbours(i, w, n);
        for (ch, dst) in rgb.iter_mut().enumerate() {
            let v = |j: usize| pixels[j][ch];
            *dst = (v(a) + v(c) + v(g) + v(k) + 2. * (v(b) + v(d) + v(f) + v(h)) + 4. * v(e)) / 16.;
        }
    }
    let mut ink = vec![false; n];
    for (i, mark) in ink.iter_mut().enumerate() {
        let [_, u, _, l, _, r, _, d, _] = neighbours(i, w, n);
        *mark = (0..3).any(|ch| {
            let v = |j: usize| smooth[j][ch];
            let dx = v(l) - v(r);
            let dy = v(u) - v(d);
            // Rescue faint pencil strokes whose opposite gradients cancel at the centre.
            let valley = v(l).min(v(r)).max(v(u).min(v(d))) - pixels[i][ch];
            dx * dx + dy * dy >= 0.10 * 0.10 || valley > 0.065
        });
    }
    // Morphological closing bridges gaps of one or two samples without further thickening.
    let expanded: Vec<_> = (0..n).map(|i| neighbours(i, w, n).into_iter().any(|j| ink[j])).collect();
    for (i, p) in pixels.iter_mut().enumerate() {
        *p = if neighbours(i, w, n).into_iter().all(|j| expanded[j]) { [0., 0., 0., 1.] } else { [1.; 4] };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn faint_broken_pencil_becomes_a_continuous_black_line() {
        let mut pixels = vec![[1.; 4]; 24 * 24];
        for x in 3..21 {
            if x != 10 && x != 11 {
                pixels[12 * 24 + x] = [0.89, 0.89, 0.89, 1.];
            }
        }
        trace(&mut pixels, 24, 24);
        assert!(pixels[12 * 24 + 3..12 * 24 + 21].iter().all(|p| *p == [0., 0., 0., 1.]));
        assert_eq!(pixels[0], [1.; 4]);
    }

    #[test]
    fn color_boundaries_remain_but_solid_regions_turn_white() {
        let mut pixels = vec![[1., 0., 0., 1.]; 24 * 24];
        for row in pixels.chunks_mut(24) {
            row[12..].fill([0., 0.3, 0., 1.]);
        }
        trace(&mut pixels, 24, 24);
        for row in pixels.chunks(24) {
            assert_eq!(row[2], [1.; 4]);
            assert_eq!(row[11], [0., 0., 0., 1.]);
            assert_eq!(row[22], [1.; 4]);
        }
    }
}
