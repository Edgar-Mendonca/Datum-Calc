//! Contour plots (0.2.28): the levels of a value over a grid of two inputs, and the lines where it takes each level
//! (marching squares). The window colours the grid and draws the lines as given.

/// About `n` round levels between the least and greatest value: steps of 1, 2, 2.5 or 5 times a power of ten.
pub fn levels(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    // A value that is the same everywhere but for round-off (sin² + cos²), or too small to divide, has no levels.
    if !(lo.is_finite() && hi.is_finite()) || hi - lo <= 1e-12 * lo.abs().max(hi.abs()) || hi - lo < 1e-290 { return vec![]; }
    let raw = (hi - lo) / n as f64;
    let p = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * p).find(|s| *s >= raw * 0.999).unwrap_or(10.0 * p);
    if !(step.is_finite() && step > 0.0) || (hi - lo) / step > 4.0 * n as f64 { return vec![]; }
    let (first, last) = ((lo / step).ceil() as i64, (hi / step).floor() as i64);
    // Each level to 12 figures (0.3, not 0.30000000000000004); one exactly at an end touches only a corner, so is left out.
    (first..=last).map(|k| if k == 0 { 0.0 } else { format!("{:.11e}", k as f64 * step).parse().unwrap_or(k as f64 * step) }).filter(|v| *v > lo && *v < hi).collect()
}

/// The line segments where `z` equals `level`, as x1, y1, x2, y2 in the coordinates of `xs` and `ys`. `z` holds
/// the grid row by row (`ys.len()` rows of `xs.len()` values); a cell with a missing corner (NaN) has no line.
pub fn lines(xs: &[f64], ys: &[f64], z: &[f64], level: f64) -> Vec<f64> {
    let (nx, ny) = (xs.len(), ys.len());
    let mut out = vec![];
    if nx < 2 || ny < 2 || z.len() != nx * ny { return out; }
    let at = |i: usize, j: usize| z[j * nx + i];
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            // Corners counter-clockwise from the lower left.
            let c = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            if c.iter().any(|v| !v.is_finite()) { continue; }
            let p = [(xs[i], ys[j]), (xs[i + 1], ys[j]), (xs[i + 1], ys[j + 1]), (xs[i], ys[j + 1])];
            let above: Vec<bool> = c.iter().map(|v| *v > level).collect();
            // Where the level crosses each edge (edge k runs from corner k to corner k + 1).
            let cross = |k: usize| {
                let (a, b) = (k, (k + 1) % 4);
                let t = (level - c[a]) / (c[b] - c[a]);
                (p[a].0 + t * (p[b].0 - p[a].0), p[a].1 + t * (p[b].1 - p[a].1))
            };
            let edges: Vec<usize> = (0..4).filter(|k| above[*k] != above[(*k + 1) % 4]).collect();
            let pairs: Vec<(usize, usize)> = match edges.len() {
                2 => vec![(edges[0], edges[1])],
                4 => {
                    // A saddle: the cell's middle value says which corners the lines go round.
                    let mid = c.iter().sum::<f64>() / 4.0 > level;
                    if mid == above[0] { vec![(0, 1), (2, 3)] } else { vec![(3, 0), (1, 2)] }
                }
                _ => vec![],
            };
            for (a, b) in pairs {
                let (p1, p2) = (cross(a), cross(b));
                out.extend([p1.0, p1.1, p2.0, p2.1]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_levels() {
        assert_eq!(levels(0.0, 10.0, 10), vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        assert_eq!(levels(0.0, 100.0, 4), vec![25.0, 50.0, 75.0]);
        let l = levels(0.13, 0.97, 10);
        assert_eq!(l.len(), 8);
        assert!((l[0] - 0.2).abs() < 1e-12 && (l[7] - 0.9).abs() < 1e-12, "{l:?}");
        // Zero is a level when the values cross it.
        assert_eq!(levels(-1.0, 1.0, 10).len(), 9);
        assert!(levels(-1.0, 1.0, 10).contains(&0.0));
        assert!(levels(1.0, 1.0, 8).is_empty() && levels(f64::NAN, 1.0, 8).is_empty());
        // The review's cases: a range too small to divide (it looped without end), round-off only, rounded values.
        assert!(levels(0.0, 5e-324, 10).is_empty() && levels(0.0, 3e-323, 10).is_empty() && levels(0.0, 1e-300, 10).is_empty());
        assert!(levels(0.9999999999999999, 1.0, 10).is_empty());
        assert!(levels(0.0, 1.0, 10).contains(&0.3) && levels(0.0, 6e304, 10).contains(&3e304));
        assert!(levels(0.0, 1.7e308, 10).len() >= 5);
    }

    #[test]
    fn a_circle() {
        // z = x² + y² on a grid: the level 1 line lies on the unit circle.
        let g: Vec<f64> = (0..41).map(|i| -2.0 + 4.0 * i as f64 / 40.0).collect();
        let z: Vec<f64> = g.iter().flat_map(|y| g.iter().map(move |x| x * x + y * y)).collect();
        let s = lines(&g, &g, &z, 1.0);
        assert!(s.len() >= 4 * 40);
        for p in s.chunks(2) { assert!((p[0].hypot(p[1]) - 1.0).abs() < 0.01, "{p:?}"); }
        // A cell with a missing corner has no line; a level outside the values has none.
        let mut z2 = z.clone();
        z2.iter_mut().for_each(|v| if *v < 1.2 { *v = f64::NAN });
        assert!(lines(&g, &g, &z2, 1.0).is_empty());
        assert!(lines(&g, &g, &z, 100.0).is_empty());
    }
}
