//! Root finding: Brent's method in a range, after a scan for a sign change.

/// The x in [a, b] where f(x) = 0. If f has the same sign at both ends, the range is scanned in
/// 200 steps for a change of sign first. Points where f cannot be worked out are skipped.
pub fn root(f: &mut dyn FnMut(f64) -> f64, a: f64, b: f64) -> Result<f64, String> { root_checked(f, a, b).map(|r| r.0) }

/// How a root was found (0.3.0): on a point of the scan exactly, by Brent's method from a change of sign, or where
/// the equation only touches zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Found { Exact, Brent, Touch }

/// A root and whether f only touches zero there (a double root, found without a change of sign).
///
/// A change of sign is a root only when f comes close to zero on both sides of it (0.2.33): a pole (1/(x − c)) or a
/// jump (a step from −1 to 1) changes sign without passing through zero, and is reported as such, not as a root.
/// Every change of sign in the range is tried in turn. With none, the point where |f| is least is refined: when f
/// reaches zero there, as (x − c)² does, it is a root that only touches zero.
pub fn root_checked(f: &mut dyn FnMut(f64) -> f64, a: f64, b: f64) -> Result<(f64, Found), String> {
    if !(a.is_finite() && b.is_finite()) || a == b { return Err("The range is empty".into()); }
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    let n = 200;
    let mut pts: Vec<(f64, f64)> = vec![];
    for i in 0..=n {
        let x = lo + (hi - lo) * i as f64 / n as f64;
        let y = f(x);
        if !y.is_finite() { continue; }
        if y == 0.0 { return Ok((x, Found::Exact)); }
        pts.push((x, y));
    }
    if pts.is_empty() { return Err("The equation cannot be worked out anywhere".into()); }
    let mut rejected: Option<(f64, bool)> = None;
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if y0.signum() == y1.signum() { continue; }
        let scale = y0.abs().max(y1.abs());
        match brent(f, x0, x1, y0, y1) {
            Ok((x, fa, fb)) => {
                // Both sides of the final bracket near zero: f passes through zero. Else a pole (one side huge) or a jump.
                let big = fa.abs().max(fb.abs());
                if big <= 1e-3 * scale { return Ok((x, Found::Brent)); }
                rejected.get_or_insert((x, big > scale));
            }
            Err(x) => { rejected.get_or_insert((x, true)); }
        }
    }
    // No change of sign through zero: a root that only touches zero, where |f| is least. It must fall to zero there,
    // not level off above it: |f| at the least point is a small part of |f| a little way off on both sides (0.2.33:
    // (x − 1)² + 0.01 over a wide range, or cosh(x) − 0.999, have a least value above zero and no root).
    let i = (0..pts.len()).min_by(|&i, &j| pts[i].1.abs().total_cmp(&pts[j].1.abs())).unwrap();
    let (l, h) = (pts[i.saturating_sub(1)].0, pts[(i + 1).min(pts.len() - 1)].0);
    if l < h {
        let mut g = |x: f64| { let y = f(x); y.is_finite().then_some(y.abs()) };
        if let Ok(x) = crate::optim::min_range(&mut g, l, h) {
            let (m, d) = (f(x).abs(), 1e-5 * x.abs().max(1e-6 * (hi - lo)));
            let near = f(x - d).abs().min(f(x + d).abs());
            if m.is_finite() && near.is_finite() && m <= 1e-3 * near { return Ok((x, Found::Touch)); }
        }
    }
    let at = |x: f64| { let t = format!("{:.6}", x); let t = t.trim_end_matches('0').trim_end_matches('.').to_string(); if t == "-0" { "0".into() } else { t } };
    Err(match rejected {
        Some((x, true)) => format!("No root: the equation changes sign near x = {} by going to infinity (a pole), not through zero", at(x)),
        Some((x, false)) => format!("No root: the equation jumps across zero near x = {} without reaching it", at(x)),
        None => "No root".into(),
    })
}

/// Brent's method on a bracket (Brent 1973, "Algorithms for Minimization without Derivatives", ch. 4): the point,
/// and f at both ends of the final bracket; or where f could not be worked out.
fn brent(f: &mut dyn FnMut(f64) -> f64, mut a: f64, mut b: f64, mut fa: f64, mut fb: f64) -> Result<(f64, f64, f64), f64> {
    if fa.abs() < fb.abs() { std::mem::swap(&mut a, &mut b); std::mem::swap(&mut fa, &mut fb); }
    let (mut c, mut fc, mut d, mut mflag) = (a, fa, a, true);
    for _ in 0..200 {
        if fb == 0.0 { return Ok((b, 0.0, 0.0)); }
        if (b - a).abs() <= 1e-14 * b.abs().max(1e-300) { return Ok((b, fa, fb)); }
        let mut s = if fa != fc && fb != fc {
            a * fb * fc / ((fa - fb) * (fa - fc)) + b * fa * fc / ((fb - fa) * (fb - fc)) + c * fa * fb / ((fc - fa) * (fc - fb))
        } else { b - fb * (b - a) / (fb - fa) };
        let q = (3.0 * a + b) / 4.0;
        let out = !((s > q.min(b)) && (s < q.max(b)));
        if out || (mflag && (s - b).abs() >= (b - c).abs() / 2.0) || (!mflag && (s - b).abs() >= (c - d).abs() / 2.0)
            || (mflag && (b - c).abs() < 1e-15) || (!mflag && (c - d).abs() < 1e-15) {
            s = (a + b) / 2.0;
            mflag = true;
        } else { mflag = false; }
        let mut fs = f(s);
        if !fs.is_finite() { s = (a + b) / 2.0; fs = f(s); if !fs.is_finite() { return Err(s); } }
        d = c;
        c = b;
        fc = fb;
        if fa.signum() != fs.signum() { b = s; fb = fs; } else { a = s; fa = fs; }
        if fa.abs() < fb.abs() { std::mem::swap(&mut a, &mut b); std::mem::swap(&mut fa, &mut fb); }
    }
    Ok((b, fa, fb))
}

/// An LU factorisation with partial pivoting of A with each row scaled to its largest entry, so a pivot is
/// judged beside its column whatever the sizes of the rows (rows 1 m apart from rows 1 µm apart).
pub struct Lu { m: Vec<Vec<f64>>, s: Vec<f64>, p: Vec<usize>, sign: f64 }

impl Lu {
    /// None when A is singular: a pivot negligible beside the largest entry of its column.
    pub fn new(mut a: Vec<Vec<f64>>) -> Option<Lu> {
        let n = a.len();
        if a.iter().any(|r| r.len() != n || r.iter().any(|v| !v.is_finite())) { return None; }
        let s: Vec<f64> = a.iter().map(|r| r.iter().fold(0.0f64, |m, v| m.max(v.abs()))).collect();
        if s.contains(&0.0) { return None; }
        for (r, k) in a.iter_mut().zip(&s) { r.iter_mut().for_each(|v| *v /= k); }
        let col: Vec<f64> = (0..n).map(|k| a.iter().fold(0.0f64, |m, r| m.max(r[k].abs()))).collect();
        let (mut p, mut sign): (Vec<usize>, f64) = ((0..n).collect(), 1.0);
        for k in 0..n {
            let q = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
            if a[q][k].abs() <= 1e-13 * col[k] { return None; }
            if q != k { a.swap(k, q); p.swap(k, q); sign = -sign; }
            for i in k + 1..n {
                let f = a[i][k] / a[k][k];
                a[i][k] = f;
                if f == 0.0 { continue; }
                let (top, rest) = a.split_at_mut(i);
                for (x, y) in rest[0][k + 1..].iter_mut().zip(&top[k][k + 1..]) { *x -= f * y; }
            }
        }
        Some(Lu { m: a, s, p, sign })
    }

    /// x with A x = b; None if it is not finite.
    pub fn solve(&self, b: &[f64]) -> Option<Vec<f64>> {
        let n = self.m.len();
        let mut x: Vec<f64> = self.p.iter().map(|&i| b[i] / self.s[i]).collect();
        for i in 0..n { for j in 0..i { x[i] -= self.m[i][j] * x[j]; } }
        for i in (0..n).rev() { for j in i + 1..n { x[i] -= self.m[i][j] * x[j]; } x[i] /= self.m[i][i]; }
        x.iter().all(|v| v.is_finite()).then_some(x)
    }

    /// The determinant: the pivots, a sign per row swap, and the row scales put back.
    pub fn det(&self) -> f64 { (0..self.m.len()).fold(self.sign, |d, i| d * self.m[i][i] * self.s[self.p[i]]) }
}

/// x with A x = b; None when A is singular.
pub fn linear(a: Vec<Vec<f64>>, b: Vec<f64>) -> Option<Vec<f64>> {
    if a.len() != b.len() { return None; }
    Lu::new(a)?.solve(&b)
}

/// The least-squares x for an m × n system A x ≈ b (m ≥ n), by Householder QR with each column scaled to unit
/// length first; None when the columns are not independent (a diagonal of R negligible beside the largest).
// The column index j reaches into every row below the diagonal, so a range reads clearer than an iterator here.
#[allow(clippy::needless_range_loop)]
pub fn lstsq(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let (m, n) = (a.len(), a.first()?.len());
    if m < n || n == 0 || b.len() != m { return None; }
    let sc: Vec<f64> = (0..n).map(|j| a.iter().map(|r| r[j] * r[j]).sum::<f64>().sqrt()).collect();
    if !sc.iter().all(|s| s.is_finite() && *s > 0.0) { return None; }
    let mut q: Vec<Vec<f64>> = a.iter().map(|r| r.iter().zip(&sc).map(|(v, s)| v / s).collect()).collect();
    let mut y = b.to_vec();
    let mut rmax = 0.0f64;
    for k in 0..n {
        // The reflection that zeroes column k below the diagonal, applied to the rest and to y.
        let norm = (k..m).map(|i| q[i][k] * q[i][k]).sum::<f64>().sqrt();
        if norm == 0.0 { return None; }
        let alpha = if q[k][k] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = (k..m).map(|i| q[i][k]).collect();
        v[0] -= alpha;
        let vv: f64 = v.iter().map(|x| x * x).sum();
        if vv > 0.0 {
            for j in k..n {
                let d = 2.0 * (k..m).map(|i| v[i - k] * q[i][j]).sum::<f64>() / vv;
                for i in k..m { q[i][j] -= d * v[i - k]; }
            }
            let d = 2.0 * (k..m).map(|i| v[i - k] * y[i]).sum::<f64>() / vv;
            for i in k..m { y[i] -= d * v[i - k]; }
        }
        rmax = rmax.max(q[k][k].abs());
    }
    if (0..n).any(|k| q[k][k].abs() <= 1e-10 * rmax) { return None; }
    let mut x = vec![0.0; n];
    for k in (0..n).rev() { x[k] = (y[k] - (k + 1..n).map(|j| q[k][j] * x[j]).sum::<f64>()) / q[k][k]; }
    let x: Vec<f64> = x.iter().zip(&sc).map(|(v, s)| v / s).collect();
    x.iter().all(|v| v.is_finite()).then_some(x)
}
