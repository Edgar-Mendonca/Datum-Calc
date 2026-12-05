//! Least and greatest values (0.2.19): over a range of one variable by a scan and Brent's method, and from starting
//! guesses for several, with equality and inequality constraints, by an augmented Lagrangian with BFGS steps.
//! Pure numbers: the sheet scales its variables and constraints before they arrive here.

/// Why no optimum was found.
#[derive(Debug, PartialEq)]
pub enum Fail {
    /// The objective falls without limit (or a variable runs off without end).
    Unbounded,
    /// The constraints cannot all be met near the guesses: the largest scaled violation left.
    Infeasible(f64),
    /// The objective cannot be worked out at the guesses.
    Undefined,
}

/// The least value of f over [a, b]: the best of 200 evenly spaced points, then Brent's method between its
/// neighbours, so the result is the global least value unless a narrower dip hides between two points.
/// Points where f cannot be worked out are skipped. None if it can be worked out nowhere.
pub fn min_range(f: &mut dyn FnMut(f64) -> Option<f64>, a: f64, b: f64) -> Option<f64> {
    const N: usize = 200;
    let xs: Vec<f64> = (0..=N).map(|i| if i == N { b } else { a + (b - a) * i as f64 / N as f64 }).collect();
    let fs: Vec<f64> = xs.iter().map(|&x| f(x).filter(|v| !v.is_nan()).unwrap_or(f64::INFINITY)).collect();
    let i = (0..=N).min_by(|&p, &q| fs[p].total_cmp(&fs[q]))?;
    if fs[i] == f64::INFINITY { return None; }
    let (lo, hi) = (xs[i.saturating_sub(1)], xs[(i + 1).min(N)]);
    let mut g = |x: f64| f(x).filter(|v| !v.is_nan()).unwrap_or(f64::INFINITY);
    let x = brent(&mut g, lo, hi, xs[i], fs[i]);
    Some(if g(x) <= fs[i] { x } else { xs[i] })
}

/// Brent's minimisation on [a, b] from the point x (value fx): golden sections, with parabolic steps when they fit.
fn brent(f: &mut dyn FnMut(f64) -> f64, mut a: f64, mut b: f64, x: f64, fx: f64) -> f64 {
    const C: f64 = 0.381_966_011_250_105_1;
    let (mut x, mut w, mut v) = (x, x, x);
    let (mut fx, mut fw, mut fv) = (fx, fx, fx);
    let (mut d, mut e) = (0.0f64, 0.0f64);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        let tol = 1e-10 * x.abs() + 1e-14 * (b - a).abs().max(f64::MIN_POSITIVE);
        let t2 = 2.0 * tol;
        if (x - m).abs() <= t2 - 0.5 * (b - a) { break; }
        let mut golden = true;
        if e.abs() > tol {
            let r = (x - w) * (fx - fv);
            let mut q = (x - v) * (fx - fw);
            let mut p = (x - v) * q - (x - w) * r;
            q = 2.0 * (q - r);
            if q > 0.0 { p = -p; } else { q = -q; }
            if p.abs() < (0.5 * q * e).abs() && p > q * (a - x) && p < q * (b - x) {
                e = d;
                d = p / q;
                let u = x + d;
                if u - a < t2 || b - u < t2 { d = if x < m { tol } else { -tol }; }
                golden = false;
            }
        }
        if golden { e = if x < m { b - x } else { a - x }; d = C * e; }
        let u = if d.abs() >= tol { x + d } else if d > 0.0 { x + tol } else { x - tol };
        let fu = f(u);
        if fu <= fx {
            if u < x { b = x; } else { a = x; }
            (v, fv, w, fw, x, fx) = (w, fw, x, fx, u, fu);
        } else {
            if u < x { a = u; } else { b = u; }
            if fu <= fw || w == x { (v, fv, w, fw) = (w, fw, u, fu); } else if fu <= fv || v == x || v == w { (v, fv) = (u, fu); }
        }
    }
    x
}

/// The objective and the constraints at a point, or None where they cannot be worked out.
pub type Problem<'a> = dyn FnMut(&[f64]) -> Option<(f64, Vec<f64>)> + 'a;

/// The least value of an objective from the guess z0, subject to constraints c_i(z) = 0 (where `eq[i]`) or c_i(z) ≤ 0.
/// `p(z)` gives the objective and every constraint, or None where they cannot be worked out. The variables, objective
/// and constraints should be of order one at the guess (the caller scales them). A local optimum.
pub fn min_from(p: &mut Problem, z0: &[f64], eq: &[bool]) -> Result<Vec<f64>, Fail> {
    let n = z0.len();
    let (f0, c0) = p(z0).filter(|(f, c)| f.is_finite() && c.iter().all(|v| v.is_finite())).ok_or(Fail::Undefined)?;
    // The objective's scale: its size at the guess, or how fast it moves there when it is about zero.
    let mut fs = f0.abs();
    if fs < 1e-12 {
        let h = 1e-4;
        for j in 0..n {
            let mut z = z0.to_vec();
            z[j] += h;
            if let Some((f1, _)) = p(&z) { if f1.is_finite() { fs = fs.max((f1 - f0).abs() / h); } }
        }
    }
    let fs = if fs > 0.0 && fs.is_finite() { fs } else { 1.0 };
    let m = c0.len();
    let (mut lam, mut mu) = (vec![0.0; m], 10.0);
    let mut z = z0.to_vec();
    let mut viol_prev = f64::INFINITY;
    let viol = |c: &[f64]| c.iter().zip(eq).fold(0.0f64, |m, (v, &e)| m.max(if e { v.abs() } else { v.max(0.0) }));
    for _ in 0..60 {
        // The augmented Lagrangian for these multipliers and this penalty.
        let mut lag = |z: &[f64]| -> f64 {
            let Some((f, c)) = p(z) else { return f64::INFINITY };
            let mut l = f / fs;
            for i in 0..m {
                l += if eq[i] { lam[i] * c[i] + 0.5 * mu * c[i] * c[i] } else { ((lam[i] + mu * c[i]).max(0.0).powi(2) - lam[i] * lam[i]) / (2.0 * mu) };
            }
            if l.is_nan() { f64::INFINITY } else { l }
        };
        z = bfgs(&mut lag, &z)?;
        let Some((f, c)) = p(&z) else { return Err(Fail::Undefined) };
        if !f.is_finite() || f / fs < -1e12 || z.iter().any(|v| v.abs() > 1e12) { return Err(Fail::Unbounded); }
        let v = viol(&c);
        let old = lam.clone();
        for i in 0..m { lam[i] = if eq[i] { lam[i] + mu * c[i] } else { (lam[i] + mu * c[i]).max(0.0) }; }
        let dl = lam.iter().zip(&old).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
        if v <= 1e-10 && dl <= 1e-8 * (1.0 + lam.iter().fold(0.0f64, |m, a| m.max(a.abs()))) { return Ok(z); }
        if m == 0 { return Ok(z); }
        if v > 0.25 * viol_prev { mu = (mu * 10.0).min(1e12); }
        viol_prev = v;
    }
    let v = p(&z).map(|(_, c)| viol(&c)).unwrap_or(f64::INFINITY);
    if v <= 1e-7 { Ok(z) } else { Err(Fail::Infeasible(v)) }
}

/// The gradient by central differences.
fn grad(f: &mut dyn FnMut(&[f64]) -> f64, z: &[f64], fz: f64) -> Vec<f64> {
    let mut g = vec![0.0; z.len()];
    let mut zz = z.to_vec();
    for j in 0..z.len() {
        let h = 1e-7 * z[j].abs().max(1.0);
        zz[j] = z[j] + h;
        let a = f(&zz);
        zz[j] = z[j] - h;
        let b = f(&zz);
        zz[j] = z[j];
        // On the edge of where f is defined, a one-sided difference.
        g[j] = match (a.is_finite(), b.is_finite()) { (true, true) => (a - b) / (2.0 * h), (true, false) => (a - fz) / h, (false, true) => (fz - b) / h, _ => 0.0 };
    }
    g
}

/// Unconstrained least value by BFGS with a backtracking line search; stops at the noise of the differences.
fn bfgs(f: &mut dyn FnMut(&[f64]) -> f64, z0: &[f64]) -> Result<Vec<f64>, Fail> {
    let n = z0.len();
    let mut z = z0.to_vec();
    let mut fz = f(&z);
    if !fz.is_finite() { return Err(Fail::Undefined); }
    let mut g = grad(f, &z, fz);
    let mut h = vec![vec![0.0; n]; n];
    for (i, r) in h.iter_mut().enumerate() { r[i] = 1.0; }
    let mut fresh = true;
    for _ in 0..2000 {
        if g.iter().all(|v| v.abs() <= 1e-10 * fz.abs().max(1.0)) { break; }
        let mut d: Vec<f64> = h.iter().map(|r| -r.iter().zip(&g).map(|(a, b)| a * b).sum::<f64>()).collect();
        let mut slope: f64 = d.iter().zip(&g).map(|(a, b)| a * b).sum();
        // Not downhill (the update has lost its way): start again from the gradient.
        if slope >= 0.0 {
            for (i, r) in h.iter_mut().enumerate() { r.iter_mut().for_each(|v| *v = 0.0); r[i] = 1.0; }
            d = g.iter().map(|v| -v).collect();
            slope = -g.iter().map(|v| v * v).sum::<f64>();
            fresh = true;
        }
        // A first step of at most 1 in the scaled variables (they are of order one).
        let len = d.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let mut a = if fresh && len > 1.0 { 1.0 / len } else { 1.0 };
        let at = |a: f64| -> Vec<f64> { z.iter().zip(&d).map(|(x, s)| x + a * s).collect() };
        let found = loop {
            let zn = at(a);
            let fnew = f(&zn);
            if fnew.is_finite() && fnew <= fz + 1e-4 * a * slope { break Some((zn, fnew)); }
            a *= 0.5;
            if a * len < 1e-14 * z.iter().fold(1.0f64, |m, v| m.max(v.abs())) { break None; }
        };
        // No step down this way: the curvature learnt may be wrong (a constraint's penalty starts or stops), so try
        // again from the gradient; from the gradient too, this is the least value the differences can see.
        let Some((mut zn, mut fnew)) = found else {
            if fresh { return Ok(z); }
            for (i, r) in h.iter_mut().enumerate() { r.iter_mut().for_each(|v| *v = 0.0); r[i] = 1.0; }
            fresh = true;
            continue;
        };
        // A full step that fell as fast as the slope said (no curvature yet): go further while it keeps falling,
        // so a long way to the optimum, or none at all, is found in few steps.
        if a == 1.0 && fnew - fz <= 0.9 * slope {
            for _ in 0..60 {
                a *= 2.0;
                let z2 = at(a);
                let f2 = f(&z2);
                if f2.is_nan() || f2 >= fnew { break; }
                (zn, fnew) = (z2, f2);
                if zn.iter().any(|v| v.abs() > 1e12) { break; }
            }
        }
        if fnew < -1e12 * fz.abs().max(1.0) || zn.iter().any(|v| v.abs() > 1e12) { return Err(Fail::Unbounded); }
        let gn = grad(f, &zn, fnew);
        let s: Vec<f64> = zn.iter().zip(&z).map(|(a, b)| a - b).collect();
        let y: Vec<f64> = gn.iter().zip(&g).map(|(a, b)| a - b).collect();
        let sy: f64 = s.iter().zip(&y).map(|(a, b)| a * b).sum();
        let small = (fz - fnew).abs() <= 1e-15 * fz.abs().max(1e-300) && s.iter().zip(&zn).all(|(d, x)| d.abs() <= 1e-12 * x.abs().max(1.0));
        (z, fz, g) = (zn, fnew, gn);
        if small { break; }
        if sy > 1e-300 {
            if fresh {
                // The first step sets the scale of the inverse Hessian.
                let yy: f64 = y.iter().map(|v| v * v).sum();
                for (i, r) in h.iter_mut().enumerate() { r.iter_mut().for_each(|v| *v = 0.0); r[i] = sy / yy; }
                fresh = false;
            }
            let hy: Vec<f64> = h.iter().map(|r| r.iter().zip(&y).map(|(a, b)| a * b).sum()).collect();
            let yhy: f64 = y.iter().zip(&hy).map(|(a, b)| a * b).sum();
            for i in 0..n {
                for j in 0..n {
                    h[i][j] += ((sy + yhy) * s[i] * s[j]) / (sy * sy) - (hy[i] * s[j] + s[i] * hy[j]) / sy;
                }
            }
        }
    }
    Ok(z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range() {
        // (x − 2)² + 1 on [0, 5]; an end point; a function undefined over part of the range.
        let x = min_range(&mut |x| Some((x - 2.0).powi(2) + 1.0), 0.0, 5.0).unwrap();
        assert!((x - 2.0).abs() < 1e-7, "{x}");
        assert_eq!(min_range(&mut |x| Some(x), 1.0, 3.0), Some(1.0));
        let x = min_range(&mut |x: f64| if x < 1.0 { None } else { Some(x.ln() - x / 3.0) }, 0.0, 9.0).unwrap();
        assert!((x - 9.0).abs() < 1e-9, "{x}");
        // The global least value of a function with several dips.
        let x = min_range(&mut |x: f64| Some(x.sin() + 0.1 * x), 0.0, 20.0).unwrap();
        assert!((x - (2.0 * std::f64::consts::PI - (-0.1f64).acos())).abs() < 1e-7, "{x}");
        assert_eq!(min_range(&mut |_| None, 0.0, 1.0), None);
    }

    #[test]
    fn unconstrained() {
        let z = min_from(&mut |z: &[f64]| Some(((1.0 - z[0]).powi(2) + 100.0 * (z[1] - z[0] * z[0]).powi(2), vec![])), &[-1.2, 1.0], &[]).unwrap();
        assert!((z[0] - 1.0).abs() < 1e-6 && (z[1] - 1.0).abs() < 1e-6, "{z:?}");
        assert_eq!(min_from(&mut |z: &[f64]| Some((z[0], vec![])), &[1.0], &[]), Err(Fail::Unbounded));
    }

    #[test]
    fn constrained() {
        // Least x + y on the unit circle: (−1/√2, −1/√2).
        let z = min_from(&mut |z: &[f64]| Some((z[0] + z[1], vec![z[0] * z[0] + z[1] * z[1] - 1.0])), &[1.0, 0.5], &[true]).unwrap();
        let r = -(0.5f64).sqrt();
        assert!((z[0] - r).abs() < 1e-8 && (z[1] - r).abs() < 1e-8, "{z:?}");
        // An inequality that binds, and one that does not: least (x−3)² + (y−2)² with x + y ≤ 4, x ≥ 0.
        let z = min_from(&mut |z: &[f64]| Some(((z[0] - 3.0).powi(2) + (z[1] - 2.0).powi(2), vec![z[0] + z[1] - 4.0, -z[0]])), &[1.0, 1.0], &[false, false]).unwrap();
        assert!((z[0] - 2.5).abs() < 1e-8 && (z[1] - 1.5).abs() < 1e-8, "{z:?}");
        // Constraints that cannot be met.
        assert!(matches!(min_from(&mut |z: &[f64]| Some((z[0], vec![z[0] * z[0] + 1.0])), &[1.0], &[true]), Err(Fail::Infeasible(_))));
    }
}
