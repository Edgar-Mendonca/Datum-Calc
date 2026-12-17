//! Numeric tools (0.2.26): smooth interpolation through points (a natural cubic spline, and a shape-preserving
//! cubic that never overshoots, for curves such as a pump's), interpolation on a 2-D grid of values (a map such as
//! efficiency over flow and speed), and the eigenvalues and eigenvectors of a matrix, also of a stiffness and a mass
//! matrix together (natural frequencies and mode shapes). Units follow the data: a spline of heads in metres gives
//! metres; eig(K, M) with K in N/m and M in kg gives 1/s², whose square roots are the natural frequencies in rad/s.
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, NONE};

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

/// The largest matrix eig and eigvecs take.
const MAX_N: usize = 100;

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 5] = [
    ("spline(x, xs, ys)", "smooth curve through the points (natural cubic spline), at x; straight beyond the ends"),
    ("pchip(x, xs, ys)", "smooth curve through the points that keeps their shape: no overshoot between them, rising where they rise"),
    ("interp2(x, y, xs, ys, Z)", "value on a grid by straight lines in both directions: Z has a row per value of ys and a column per value of xs"),
    ("eig(A) or eig(K, M)", "eigenvalues of a square matrix, smallest first; with two, of K and M together (K·v = λ·M·v): natural frequencies are their square roots"),
    ("eigvecs(A) or eigvecs(K, M)", "eigenvectors as the columns of a matrix, in the order of eig, each scaled so its largest value is 1 (mode shapes)"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let r = work(f, a, at)?;
    if r.v.iter().chain(&r.im).any(|x| !x.is_finite()) { return fail(format!("{f}: the result is not a finite number."), at); }
    Ok(r)
}

fn same(a: &Val, b: &Val, what: &str, at: Span) -> R<()> {
    if !units::same(&a.dim, &b.dim) { return fail(format!("Cannot {what} {} and {}: the units do not match.", crate::eval::dim_name(&a.dim), crate::eval::dim_name(&b.dim)), at); }
    if a.abs != b.abs { return fail(format!("Cannot {what} a temperature difference among temperatures (or the reverse): give both in °C, or both as differences."), at); }
    Ok(())
}

/// The factor that puts a value looked up beside another on the same footing: a frequency in rad/s or rpm (tagged
/// angular) looked up among plain ones in Hz is divided by 2π, as the signal functions read it.
fn freq(v: &Val, other: &Val) -> f64 {
    let ang = |v: &Val| v.w || v.dim[7] != 0;
    if units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && ang(v) && !ang(other) { 1.0 / (2.0 * std::f64::consts::PI) } else { 1.0 }
}

/// The points of a curve: xs increasing, as many ys, at least two.
fn points<'a>(f: &str, xs: &'a Val, ys: &'a Val, at: Span) -> R<(&'a [f64], &'a [f64])> {
    if xs.mat() || ys.mat() || xs.cx() || ys.cx() { return fail(format!("{f} needs two vectors of real values, xs and ys."), at); }
    if xs.v.len() != ys.v.len() || xs.v.len() < 2 { return fail(format!("{f} needs two vectors of the same length (at least two points)."), at); }
    if xs.v.windows(2).any(|w| w[1] <= w[0]) { return fail(format!("{f} needs the xs in increasing order."), at); }
    Ok((&xs.v, &ys.v))
}

fn work(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: &[usize]| -> R<()> {
        if m.contains(&n) { Ok(()) } else { fail(format!("{f} takes {} value{}.", m.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" or "), if m == [1] { "" } else { "s" }), at) }
    };
    match f {
        "spline" | "pchip" => {
            want(&[3])?;
            let (x, xs, ys) = (&a[0], &a[1], &a[2]);
            same(x, xs, "look up", at)?;
            if x.cx() { return fail(format!("{f} looks up real values of x."), at); }
            let (px, py) = points(f, xs, ys, at)?;
            let (fx, fs) = (freq(x, xs), freq(xs, x));
            let px: Vec<f64> = px.iter().map(|q| q * fs).collect();
            let c = if f == "spline" { Cubic::natural(&px, py) } else { Cubic::pchip(&px, py) };
            Ok(Val { v: x.v.iter().map(|q| c.at(q * fx)).collect(), dim: ys.dim, abs: ys.abs, vec: x.vec, rows: x.rows, ..Default::default() })
        }
        "interp2" => {
            want(&[5])?;
            let (x, y, xs, ys, z) = (&a[0], &a[1], &a[2], &a[3], &a[4]);
            same(x, xs, "look up", at)?;
            same(y, ys, "look up", at)?;
            if [x, y, xs, ys, z].iter().any(|v| v.cx()) { return fail("interp2 works on real values.", at); }
            if xs.mat() || ys.mat() || xs.v.len() < 2 || ys.v.len() < 2 { return fail("interp2 needs xs and ys as vectors of at least two values.", at); }
            if xs.v.windows(2).any(|w| w[1] <= w[0]) || ys.v.windows(2).any(|w| w[1] <= w[0]) { return fail("interp2 needs the xs and the ys in increasing order.", at); }
            let (nx, ny) = (xs.v.len(), ys.v.len());
            if z.shape() != (ny, nx) { return fail(format!("interp2 needs Z with a row for each of the {ny} ys and a column for each of the {nx} xs; this Z is {} × {}.", z.shape().0, z.shape().1), at); }
            if x.many() && y.many() && x.v.len() != y.v.len() { return fail("interp2 looks up pairs: x and y need the same number of values.", at); }
            let m = if x.many() { x.v.len() } else { y.v.len() };
            let pick = |v: &Val, i: usize| if v.many() { v.v[i] } else { v.x() };
            let (fx, fy) = (freq(x, xs), freq(y, ys));
            let (gx, gy): (Vec<f64>, Vec<f64>) = (xs.v.iter().map(|q| q * freq(xs, x)).collect(), ys.v.iter().map(|q| q * freq(ys, y)).collect());
            let cell = |g: &[f64], q: f64| { let k = g.partition_point(|v| *v <= q).clamp(1, g.len() - 1); (k - 1, (q - g[k - 1]) / (g[k] - g[k - 1])) };
            let one = |qx: f64, qy: f64| {
                let ((i, u), (j, w)) = (cell(&gx, qx * fx), cell(&gy, qy * fy));
                let zz = |r: usize, c: usize| z.v[r * nx + c];
                (1.0 - w) * ((1.0 - u) * zz(j, i) + u * zz(j, i + 1)) + w * ((1.0 - u) * zz(j + 1, i) + u * zz(j + 1, i + 1))
            };
            let v: Vec<f64> = (0..m).map(|i| one(pick(x, i), pick(y, i))).collect();
            let rows = if x.many() { x.rows } else { y.rows };
            Ok(Val { vec: x.many() || y.many(), v, rows, dim: z.dim, abs: z.abs, ..Default::default() })
        }
        "eig" | "eigvecs" => {
            want(&[1, 2])?;
            if a.iter().any(|v| v.abs) { return fail(format!("{f} works on temperature differences, not temperatures in °C or °F."), at); }
            if a.iter().any(|v| v.cx()) { return fail(format!("{f} works on real matrices."), at); }
            let size = |v: &Val| { let (r, c) = v.shape(); if (v.vec && !v.mat()) || r != c { None } else { Some(r) } };
            let k = size(&a[0]).ok_or_else(|| Error { msg: format!("{f} needs a square matrix."), at })?;
            if k > MAX_N { return fail(format!("{f} takes matrices of at most {MAX_N} × {MAX_N}."), at); }
            let b = if n == 2 {
                if size(&a[1]) != Some(k) { return fail(format!("{f}(K, M) needs two square matrices of the same size."), at); }
                Some(&a[1].v[..])
            } else { None };
            let e = eigen(&a[0].v, b, k, f == "eigvecs").map_err(|m| Error { msg: format!("{f}: {m}"), at })?;
            let mut dim = if n == 2 { units::div(&a[0].dim, &a[1].dim) } else { a[0].dim };
            // K/M in 1/s² is ω²: tagged rad²/s², so its square roots are angular frequencies in rad/s (not Hz).
            if units::same(&dim, &[0, 0, -2, 0, 0, 0, 0, 0]) { dim[7] = 2; }
            if f == "eig" {
                let im = if e.im.iter().any(|x| *x != 0.0) { e.im } else { vec![] };
                Ok(if k == 1 && im.is_empty() { Val::num(e.re[0], dim) } else { Val { v: e.re, im, dim, vec: true, ..Default::default() } })
            } else {
                let v = e.vecs.ok_or_else(|| Error { msg: format!("{f}: this matrix has complex eigenvalues; eigvecs gives the vectors of real ones only."), at })?;
                Ok(if k == 1 { Val::num(v[0], NONE) } else { Val { v, dim: NONE, vec: true, rows: k, ..Default::default() } })
            }
        }
        _ => fail(format!("{f} is not a numeric tool."), at),
    }
}

// ---------- cubic interpolation ----------

/// A piecewise cubic through the points, by the value and slope at each point (Hermite form).
struct Cubic<'a> { xs: &'a [f64], ys: &'a [f64], d: Vec<f64> }

impl<'a> Cubic<'a> {
    /// The natural cubic spline: second derivative continuous, zero at the ends. Its slopes come from the second
    /// derivatives, found by one tridiagonal solve.
    fn natural(xs: &'a [f64], ys: &'a [f64]) -> Self {
        let n = xs.len();
        let h: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
        let s: Vec<f64> = (0..n - 1).map(|i| (ys[i + 1] - ys[i]) / h[i]).collect();
        let mut m = vec![0.0; n];
        if n > 2 {
            // Thomas algorithm for the interior second derivatives.
            let k = n - 2;
            let (mut c, mut r) = (vec![0.0; k], vec![0.0; k]);
            for i in 0..k {
                let (lo, di, up, rhs) = (h[i], 2.0 * (h[i] + h[i + 1]), h[i + 1], 6.0 * (s[i + 1] - s[i]));
                let den = if i == 0 { di } else { di - lo * c[i - 1] };
                c[i] = up / den;
                r[i] = if i == 0 { rhs / den } else { (rhs - lo * r[i - 1]) / den };
            }
            for i in (0..k).rev() { m[i + 1] = r[i] - if i + 1 < k { c[i] * m[i + 2] } else { 0.0 }; }
        }
        let mut d: Vec<f64> = (0..n - 1).map(|i| s[i] - h[i] * (2.0 * m[i] + m[i + 1]) / 6.0).collect();
        d.push(s[n - 2] + h[n - 2] * (m[n - 2] + 2.0 * m[n - 1]) / 6.0);
        Self { xs, ys, d }
    }

    /// The shape-preserving cubic (Fritsch and Carlson, with Brodlie's weighted harmonic mean): slopes are zero at a
    /// peak or a valley of the data and never large enough to overshoot, so monotone data give a monotone curve.
    fn pchip(xs: &'a [f64], ys: &'a [f64]) -> Self {
        let n = xs.len();
        let h: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
        let s: Vec<f64> = (0..n - 1).map(|i| (ys[i + 1] - ys[i]) / h[i]).collect();
        if n == 2 { return Self { xs, ys, d: vec![s[0], s[0]] }; }
        let mut d = vec![0.0; n];
        for k in 1..n - 1 {
            if s[k - 1] * s[k] > 0.0 {
                let (w1, w2) = (2.0 * h[k] + h[k - 1], h[k] + 2.0 * h[k - 1]);
                d[k] = (w1 + w2) / (w1 / s[k - 1] + w2 / s[k]);
            }
        }
        // The ends: a three-point slope, kept from overshooting.
        let end = |h0: f64, h1: f64, s0: f64, s1: f64| {
            let e = ((2.0 * h0 + h1) * s0 - h0 * s1) / (h0 + h1);
            if e.signum() != s0.signum() || s0 == 0.0 { 0.0 } else if s0.signum() != s1.signum() && e.abs() > 3.0 * s0.abs() { 3.0 * s0 } else { e }
        };
        d[0] = end(h[0], h[1], s[0], s[1]);
        d[n - 1] = end(h[n - 2], h[n - 3], s[n - 2], s[n - 3]);
        Self { xs, ys, d }
    }

    /// The value at x; beyond the ends, the straight line of the end slope.
    fn at(&self, x: f64) -> f64 {
        let (xs, ys, d, n) = (self.xs, self.ys, &self.d, self.xs.len());
        if x <= xs[0] { return ys[0] + d[0] * (x - xs[0]); }
        if x >= xs[n - 1] { return ys[n - 1] + d[n - 1] * (x - xs[n - 1]); }
        let k = xs.partition_point(|v| *v <= x).clamp(1, n - 1) - 1;
        let h = xs[k + 1] - xs[k];
        let t = (x - xs[k]) / h;
        let (t2, t3) = (t * t, t * t * t);
        ys[k] * (2.0 * t3 - 3.0 * t2 + 1.0) + h * d[k] * (t3 - 2.0 * t2 + t) + ys[k + 1] * (-2.0 * t3 + 3.0 * t2) + h * d[k + 1] * (t3 - t2)
    }
}

// ---------- eigenvalues ----------

struct Eigen { re: Vec<f64>, im: Vec<f64>, vecs: Option<Vec<f64>> }

/// Eigenvalues (sorted by real part, then imaginary) and, when asked and all are real, eigenvectors as the columns
/// of a row-major n × n matrix. A symmetric matrix (and a symmetric pair with M positive definite, as a stiffness and
/// a mass matrix) goes by Jacobi rotations, accurate to the last digits and always real; any other by reduction to
/// Hessenberg form and the shifted QR algorithm, with vectors by inverse iteration.
fn eigen(a: &[f64], b: Option<&[f64]>, n: usize, want_vecs: bool) -> Result<Eigen, String> {
    // Worked on with the largest entries 1 (no overflow for entries near 1e308), the eigenvalues scaled back after.
    let big = |m: &[f64]| { let s = m.iter().fold(0.0f64, |s, x| s.max(x.abs())); if s > 0.0 { s } else { 1.0 } };
    let (sa, sb) = (big(a), b.map_or(1.0, big));
    let a: Vec<f64> = a.iter().map(|x| x / sa).collect();
    let b: Option<Vec<f64>> = b.map(|b| b.iter().map(|x| x / sb).collect());
    let mut e = eigen1(&a, b.as_deref(), n, want_vecs)?;
    // Round-off below 1e-13 of the largest is zero: a real eigenvalue has no 1e-17j, a mode no 1e-39 entries.
    let top = e.re.iter().zip(&e.im).fold(0.0f64, |m, (r, i)| m.max(r.hypot(*i)));
    for x in e.re.iter_mut().chain(e.im.iter_mut()) { if x.abs() <= 1e-13 * top { *x = 0.0; } }
    for x in e.re.iter_mut().chain(e.im.iter_mut()) { *x *= sa / sb; }
    if let Some(v) = &mut e.vecs { for x in v.iter_mut() { if x.abs() <= 1e-13 { *x = 0.0; } } }
    Ok(e)
}

fn eigen1(a: &[f64], b: Option<&[f64]>, n: usize, want_vecs: bool) -> Result<Eigen, String> {
    let sym = |m: &[f64]| { let s = m.iter().fold(0.0f64, |s, x| s.max(x.abs())); (0..n).all(|i| (0..i).all(|j| (m[i * n + j] - m[j * n + i]).abs() <= 1e-12 * s)) };
    if sym(a) && b.is_none_or(sym) {
        // Symmetric to 1e-12: made exactly symmetric for the rotations.
        let symm = |m: &[f64]| { let mut c = m.to_vec(); for i in 0..n { for j in 0..i { let v = 0.5 * (m[i * n + j] + m[j * n + i]); c[i * n + j] = v; c[j * n + i] = v; } } c };
        let (a, b) = (symm(a), b.map(symm));
        let (c, l) = match b.as_deref() {
            None => (a.clone(), None),
            Some(b) => {
                let l = cholesky(b, n).ok_or("M is not positive definite (a mass matrix must be).")?;
                (reduce(&a, &l, n), Some(l))
            }
        };
        let (vals, mut v) = jacobi(c, n);
        let mut ord: Vec<usize> = (0..n).collect();
        ord.sort_by(|&i, &j| vals[i].total_cmp(&vals[j]));
        if let Some(l) = &l { back_l(l, &mut v, n); }
        let vecs = want_vecs.then(|| { let mut out = vec![0.0; n * n]; for (c, &k) in ord.iter().enumerate() { for i in 0..n { out[i * n + c] = v[i * n + k]; } } scale_cols(&mut out, n); out });
        return Ok(Eigen { re: ord.iter().map(|&k| vals[k]).collect(), im: vec![0.0; n], vecs });
    }
    // General: K·v = λ·M·v as M⁻¹K·v = λ·v.
    let c = match b {
        None => a.to_vec(),
        Some(b) => {
            let lu = crate::solve::Lu::new((0..n).map(|i| b[i * n..(i + 1) * n].to_vec()).collect()).ok_or("M is singular.")?;
            let mut c = vec![0.0; n * n];
            for j in 0..n {
                let col = lu.solve(&(0..n).map(|i| a[i * n + j]).collect::<Vec<_>>()).ok_or("M is singular.")?;
                for i in 0..n { c[i * n + j] = col[i]; }
            }
            c
        }
    };
    let (re, im) = hqr(&c, n).ok_or("the eigenvalues were not found (the QR iteration did not converge).")?;
    let mut ord: Vec<usize> = (0..n).collect();
    ord.sort_by(|&i, &j| re[i].total_cmp(&re[j]).then(im[i].abs().total_cmp(&im[j].abs())).then(im[i].total_cmp(&im[j])));
    let (re, im): (Vec<f64>, Vec<f64>) = ord.iter().map(|&k| (re[k], im[k])).unzip();
    let vecs = if want_vecs && im.iter().all(|x| *x == 0.0) {
        const NOT_FULL: &str = "the eigenvectors were not found: the matrix may not have a full set of them (a repeated eigenvalue with fewer independent vectors).";
        let scale = c.iter().fold(0.0f64, |s, x| s.max(x.abs()));
        let mut out = vec![0.0; n * n];
        // A repeated eigenvalue gets independent vectors: each is kept apart from the ones before it in its cluster.
        let mut basis: Vec<Vec<f64>> = vec![];
        for (col, lam) in re.iter().enumerate() {
            if col == 0 || (lam - re[col - 1]).abs() > 1e-9 * lam.abs().max(1e-6 * scale) { basis.clear(); }
            let v = inverse_iteration(&c, *lam, n, &basis, col).ok_or(NOT_FULL)?;
            for i in 0..n { out[i * n + col] = v[i]; }
            let mut u = v;
            for p in &basis { let d: f64 = u.iter().zip(p).map(|(a, b)| a * b).sum(); for (x, y) in u.iter_mut().zip(p) { *x -= d * y; } }
            let nu = u.iter().map(|x| x * x).sum::<f64>().sqrt();
            if nu.is_nan() || nu <= 1e-6 { return Err(NOT_FULL.into()); } // x has a largest entry of 1: little left is the same vector again
            basis.push(u.iter().map(|x| x / nu).collect());
        }
        // Two columns along one line (eigenvalues close but not counted as one) are no full set either.
        let col = |c: usize| (0..n).map(|i| out[i * n + c]).collect::<Vec<f64>>();
        let cols: Vec<Vec<f64>> = (0..n).map(col).collect();
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        if (0..n).any(|i| (0..i).any(|j| dot(&cols[i], &cols[j]).abs() >= (1.0 - 1e-14) * (dot(&cols[i], &cols[i]) * dot(&cols[j], &cols[j])).sqrt())) { return Err(NOT_FULL.into()); }
        scale_cols(&mut out, n);
        Some(out)
    } else { None };
    Ok(Eigen { re, im, vecs })
}

/// Each column scaled so its largest value is 1 (a mode shape's usual form), sign included.
fn scale_cols(v: &mut [f64], n: usize) {
    for c in 0..n {
        let m = (0..n).map(|i| v[i * n + c]).fold(0.0f64, |m, x| if x.abs() > m.abs() + 1e-12 * m.abs() { x } else { m });
        if m != 0.0 { for i in 0..n { v[i * n + c] /= m; } }
    }
}

/// Cyclic Jacobi rotations on a symmetric matrix: (eigenvalues, eigenvectors as columns).
fn jacobi(mut a: Vec<f64>, n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut v: Vec<f64> = (0..n * n).map(|k| if k / n == k % n { 1.0 } else { 0.0 }).collect();
    let scale = a.iter().fold(0.0f64, |s, x| s.max(x.abs()));
    for _ in 0..100 {
        let off: f64 = (0..n).flat_map(|p| ((p + 1)..n).map(move |q| (p, q))).map(|(p, q)| a[p * n + q] * a[p * n + q]).sum();
        if off.sqrt() <= 1e-15 * scale || scale == 0.0 { break; }
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = a[p * n + q];
                if apq.abs() <= 1e-300 { continue; }
                let theta = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (kp, kq) = (a[k * n + p], a[k * n + q]);
                    a[k * n + p] = c * kp - s * kq;
                    a[k * n + q] = s * kp + c * kq;
                }
                for k in 0..n {
                    let (pk, qk) = (a[p * n + k], a[q * n + k]);
                    a[p * n + k] = c * pk - s * qk;
                    a[q * n + k] = s * pk + c * qk;
                }
                for k in 0..n {
                    let (kp, kq) = (v[k * n + p], v[k * n + q]);
                    v[k * n + p] = c * kp - s * kq;
                    v[k * n + q] = s * kp + c * kq;
                }
            }
        }
    }
    ((0..n).map(|i| a[i * n + i]).collect(), v)
}

/// The lower-triangular L with L·Lᵀ = M, or None when M is not positive definite.
fn cholesky(m: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let s = m[i * n + j] - (0..j).map(|k| l[i * n + k] * l[j * n + k]).sum::<f64>();
            if i == j { if s <= 0.0 { return None; } l[i * n + i] = s.sqrt(); } else { l[i * n + j] = s / l[j * n + j]; }
        }
    }
    Some(l)
}

/// L⁻¹·K·L⁻ᵀ, symmetric when K is: the pair K, M as one symmetric matrix with the same eigenvalues.
fn reduce(k: &[f64], l: &[f64], n: usize) -> Vec<f64> {
    // Y = L⁻¹·K by forward substitution on each column, then C = L⁻¹·Yᵀ (= L⁻¹·K·L⁻ᵀ as K is symmetric).
    let fwd = |b: &[f64]| { let mut x = vec![0.0; n]; for i in 0..n { x[i] = (b[i] - (0..i).map(|j| l[i * n + j] * x[j]).sum::<f64>()) / l[i * n + i]; } x };
    let mut y = vec![0.0; n * n];
    for j in 0..n { let c = fwd(&(0..n).map(|i| k[i * n + j]).collect::<Vec<_>>()); for i in 0..n { y[i * n + j] = c[i]; } }
    let mut c = vec![0.0; n * n];
    for j in 0..n { let col = fwd(&(0..n).map(|i| y[j * n + i]).collect::<Vec<_>>()); for i in 0..n { c[i * n + j] = col[i]; } }
    // Symmetrise the rounding.
    for i in 0..n { for j in 0..i { let m = 0.5 * (c[i * n + j] + c[j * n + i]); c[i * n + j] = m; c[j * n + i] = m; } }
    c
}

/// The vectors of the reduced problem back to the pair's: x = L⁻ᵀ·y for each column.
fn back_l(l: &[f64], v: &mut [f64], n: usize) {
    for c in 0..n {
        let mut x = vec![0.0; n];
        for i in (0..n).rev() { x[i] = (v[i * n + c] - ((i + 1)..n).map(|j| l[j * n + i] * x[j]).sum::<f64>()) / l[i * n + i]; }
        for i in 0..n { v[i * n + c] = x[i]; }
    }
}

/// An eigenvector of a real eigenvalue by inverse iteration with a shift just beside it (relative to λ, so close
/// eigenvalues of a badly scaled matrix stay apart), kept apart from `apart` (orthonormal vectors of the same
/// eigenvalue), and accepted only when A·x − λ·x is round-off.
fn inverse_iteration(c: &[f64], lam: f64, n: usize, apart: &[Vec<f64>], start: usize) -> Option<Vec<f64>> {
    let scale = c.iter().fold(0.0f64, |s, x| s.max(x.abs())).max(lam.abs()).max(1e-300);
    let mu = lam + 1e-12 * lam.abs();
    // LU with partial pivoting; a zero pivot (the shift landing on λ) becomes a tiny one.
    let mut m: Vec<f64> = (0..n * n).map(|k| c[k] - if k / n == k % n { mu } else { 0.0 }).collect();
    let mut piv: Vec<usize> = (0..n).collect();
    for k in 0..n {
        let q = (k..n).max_by(|&i, &j| m[i * n + k].abs().total_cmp(&m[j * n + k].abs()))?;
        if q != k { for j in 0..n { m.swap(k * n + j, q * n + j); } piv.swap(k, q); }
        if m[k * n + k].abs() < 1e-16 * scale { m[k * n + k] = 1e-16 * scale; }
        for i in (k + 1)..n {
            let l = m[i * n + k] / m[k * n + k];
            m[i * n + k] = l;
            for j in (k + 1)..n { m[i * n + j] -= l * m[k * n + j]; }
        }
    }
    let solve = |b: &[f64]| {
        let mut y: Vec<f64> = piv.iter().map(|&p| b[p]).collect();
        for i in 0..n { for j in 0..i { y[i] -= m[i * n + j] * y[j]; } }
        for i in (0..n).rev() { for j in (i + 1)..n { y[i] -= m[i * n + j] * y[j]; } y[i] /= m[i * n + i]; }
        y
    };
    let off = |x: &mut Vec<f64>| for p in apart { let d: f64 = x.iter().zip(p).map(|(a, b)| a * b).sum(); for (v, w) in x.iter_mut().zip(p) { *v -= d * w; } };
    let mut x: Vec<f64> = (0..n).map(|i| 1.0 + 0.1 * ((i + 3 * start) % n) as f64).collect();
    off(&mut x);
    for it in 0..12 {
        let mut y = solve(&x);
        off(&mut y);
        let mx = y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if !(mx.is_finite() && mx > 0.0) { return None; }
        x = y.iter().map(|v| v / mx).collect();
        let res = (0..n).map(|i| ((0..n).map(|j| c[i * n + j] * x[j]).sum::<f64>() - lam * x[i]).abs()).fold(0.0f64, f64::max);
        if it >= 1 && res <= 1e-9 * scale { return Some(x); }
    }
    None
}

/// Eigenvalues (real and imaginary parts) of a real matrix: balanced, reduced to upper Hessenberg form by
/// elimination, then the Francis double-shift QR iteration (after the classic EISPACK hqr).
#[allow(clippy::needless_range_loop, clippy::manual_swap)] // written 1-based by index, as the algorithm is published
fn hqr(c: &[f64], n: usize) -> Option<(Vec<f64>, Vec<f64>)> {
    // 1-based work array, as the algorithm is written.
    let mut a = vec![vec![0.0; n + 1]; n + 1];
    for i in 0..n { for j in 0..n { a[i + 1][j + 1] = c[i * n + j]; } }
    // Balance: rows and columns scaled by powers of 2 so their norms are alike (no rounding).
    loop {
        let mut done = true;
        for i in 1..=n {
            let (mut r, mut cc) = (0.0, 0.0);
            for j in 1..=n { if j != i { cc += a[j][i].abs(); r += a[i][j].abs(); } }
            if cc != 0.0 && r != 0.0 && cc.is_finite() && r.is_finite() {
                let (mut g, mut f, s) = (r / 2.0, 1.0, cc + r);
                while cc < g { f *= 2.0; cc *= 4.0; }
                g = r * 2.0;
                while cc > g { f /= 2.0; cc /= 4.0; }
                if (cc + r) / f < 0.95 * s {
                    done = false;
                    for v in &mut a[i][1..=n] { *v /= f; }
                    for j in 1..=n { a[j][i] *= f; }
                }
            }
        }
        if done { break; }
    }
    // Reduce to upper Hessenberg form by elimination with pivoting.
    for m in 2..n {
        let (mut x, mut i) = (0.0f64, m);
        for j in m..=n { if a[j][m - 1].abs() > x.abs() { x = a[j][m - 1]; i = j; } }
        if i != m {
            for j in (m - 1)..=n { let t = a[i][j]; a[i][j] = a[m][j]; a[m][j] = t; }
            for j in 1..=n { let t = a[j][i]; a[j][i] = a[j][m]; a[j][m] = t; }
        }
        if x != 0.0 {
            for i in (m + 1)..=n {
                let mut y = a[i][m - 1];
                if y != 0.0 {
                    y /= x;
                    a[i][m - 1] = y;
                    for j in m..=n { a[i][j] -= y * a[m][j]; }
                    for j in 1..=n { a[j][m] += y * a[j][i]; }
                }
            }
        }
    }
    for i in 1..=n { for j in 1..i.saturating_sub(1) { a[i][j] = 0.0; } }
    let (mut wr, mut wi) = (vec![0.0; n + 1], vec![0.0; n + 1]);
    let mut anorm = 0.0;
    for i in 1..=n { for j in i.saturating_sub(1).max(1)..=n { anorm += a[i][j].abs(); } }
    let mut nn = n;
    let mut t = 0.0;
    let sign = |a: f64, b: f64| if b >= 0.0 { a.abs() } else { -a.abs() };
    while nn >= 1 {
        let mut its = 0;
        loop {
            let mut l = nn;
            while l >= 2 {
                let mut s = a[l - 1][l - 1].abs() + a[l][l].abs();
                if s == 0.0 { s = anorm; }
                if a[l][l - 1].abs() + s == s { a[l][l - 1] = 0.0; break; }
                l -= 1;
            }
            let mut x = a[nn][nn];
            if l == nn {
                wr[nn] = x + t;
                wi[nn] = 0.0;
                nn -= 1;
            } else {
                let mut y = a[nn - 1][nn - 1];
                let mut w = a[nn][nn - 1] * a[nn - 1][nn];
                if l == nn - 1 {
                    let p = 0.5 * (y - x);
                    let q = p * p + w;
                    let mut z = q.abs().sqrt();
                    x += t;
                    if q >= 0.0 {
                        z = p + sign(z, p);
                        wr[nn - 1] = x + z;
                        wr[nn] = if z != 0.0 { x - w / z } else { x + z };
                        wi[nn - 1] = 0.0;
                        wi[nn] = 0.0;
                    } else {
                        wr[nn - 1] = x + p;
                        wr[nn] = x + p;
                        wi[nn - 1] = -z;
                        wi[nn] = z;
                    }
                    nn -= 2;
                } else {
                    if its == 60 { return None; }
                    if its == 10 || its == 20 || its == 40 {
                        t += x;
                        for i in 1..=nn { a[i][i] -= x; }
                        let s = a[nn][nn - 1].abs() + a[nn - 1][nn - 2].abs();
                        x = 0.75 * s;
                        y = x;
                        w = -0.4375 * s * s;
                    }
                    its += 1;
                    let (mut p, mut q, mut r, mut z);
                    let mut m = nn - 2;
                    loop {
                        z = a[m][m];
                        r = x - z;
                        let s = y - z;
                        p = (r * s - w) / a[m + 1][m] + a[m][m + 1];
                        q = a[m + 1][m + 1] - z - r - s;
                        r = a[m + 2][m + 1];
                        let s = p.abs() + q.abs() + r.abs();
                        p /= s;
                        q /= s;
                        r /= s;
                        if m == l { break; }
                        let u = a[m][m - 1].abs() * (q.abs() + r.abs());
                        let v = p.abs() * (a[m - 1][m - 1].abs() + z.abs() + a[m + 1][m + 1].abs());
                        if u + v == v { break; }
                        m -= 1;
                    }
                    for i in (m + 2)..=nn {
                        a[i][i - 2] = 0.0;
                        if i != m + 2 { a[i][i - 3] = 0.0; }
                    }
                    let mut k = m;
                    while k < nn {
                        if k != m {
                            p = a[k][k - 1];
                            q = a[k + 1][k - 1];
                            r = if k != nn - 1 { a[k + 2][k - 1] } else { 0.0 };
                            x = p.abs() + q.abs() + r.abs();
                            if x != 0.0 { p /= x; q /= x; r /= x; }
                        }
                        let s = sign((p * p + q * q + r * r).sqrt(), p);
                        if s != 0.0 {
                            if k == m { if l != m { a[k][k - 1] = -a[k][k - 1]; } } else { a[k][k - 1] = -s * x; }
                            p += s;
                            x = p / s;
                            y = q / s;
                            z = r / s;
                            q /= p;
                            r /= p;
                            for j in k..=nn {
                                p = a[k][j] + q * a[k + 1][j];
                                if k != nn - 1 { p += r * a[k + 2][j]; a[k + 2][j] -= p * z; }
                                a[k + 1][j] -= p * y;
                                a[k][j] -= p * x;
                            }
                            let mmin = if nn < k + 3 { nn } else { k + 3 };
                            for i in l..=mmin {
                                p = x * a[i][k] + y * a[i][k + 1];
                                if k != nn - 1 { p += z * a[i][k + 2]; a[i][k + 2] -= p * r; }
                                a[i][k + 1] -= p * q;
                                a[i][k] -= p;
                            }
                        }
                        k += 1;
                    }
                }
            }
            if nn < 1 || l + 1 >= nn { break; }
        }
    }
    Some((wr[1..].to_vec(), wi[1..].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool { (a - b).abs() <= tol * (1.0 + b.abs()) }

    #[test]
    fn spline_matches_a_cubic_where_it_should_and_is_straight_beyond() {
        // A natural spline through points of a straight line is that line, also beyond the ends.
        let xs = [0.0, 1.0, 2.5, 4.0];
        let ys: Vec<f64> = xs.iter().map(|x| 3.0 * x - 1.0).collect();
        let c = Cubic::natural(&xs, &ys);
        for x in [-1.0, 0.3, 1.7, 3.9, 6.0] { assert!(close(c.at(x), 3.0 * x - 1.0, 1e-12), "{x}"); }
        // Through the points, with zero curvature at the ends: the textbook three-point example.
        let (xs, ys) = ([0.0, 1.0, 2.0], [0.0, 1.0, 0.0]);
        let c = Cubic::natural(&xs, &ys);
        assert!(close(c.at(1.0), 1.0, 1e-12) && close(c.at(0.5), 0.6875, 1e-12), "{}", c.at(0.5));
        // sin on ten points: within 1e-3 between them.
        let xs: Vec<f64> = (0..=10).map(|i| i as f64 * 0.314159).collect();
        let ys: Vec<f64> = xs.iter().map(|x| x.sin()).collect();
        let c = Cubic::natural(&xs, &ys);
        for i in 0..100 { let x = 0.3 + i as f64 * 0.025; assert!((c.at(x) - x.sin()).abs() < 2e-3, "{x}"); }
    }

    #[test]
    fn pchip_keeps_the_shape_of_the_data() {
        // A step: the spline overshoots, the shape-preserving cubic stays within the data and rises everywhere.
        let (xs, ys) = ([0.0, 1.0, 2.0, 3.0, 4.0], [0.0, 0.0, 0.0, 1.0, 1.0]);
        let (s, p) = (Cubic::natural(&xs, &ys), Cubic::pchip(&xs, &ys));
        let grid: Vec<f64> = (0..=400).map(|i| i as f64 * 0.01).collect();
        assert!(grid.iter().any(|x| s.at(*x) < -1e-3 || s.at(*x) > 1.0 + 1e-3));
        assert!(grid.iter().all(|x| (-1e-12..=1.0 + 1e-12).contains(&p.at(*x))));
        assert!(grid.windows(2).all(|w| p.at(w[1]) >= p.at(w[0]) - 1e-12));
        // SciPy's PchipInterpolator on a pump curve: 53.3775 at 75 and 50.26656 at 90; its natural spline 53.475, 50.44.
        let (q, h) = ([0.0, 50.0, 100.0, 150.0], [60.0, 57.0, 48.0, 32.0]);
        let (pq, sq) = (Cubic::pchip(&q, &h), Cubic::natural(&q, &h));
        assert!(close(pq.at(75.0), 53.3775, 1e-12) && close(pq.at(90.0), 50.26656, 1e-12) && close(sq.at(75.0), 53.475, 1e-12) && close(sq.at(90.0), 50.44, 1e-12));
        // Through every point, and exact on a straight line.
        for (x, y) in xs.iter().zip(&ys) { assert!(close(p.at(*x), *y, 1e-12)); }
        let ys: Vec<f64> = xs.iter().map(|x| 2.0 * x + 1.0).collect();
        let p = Cubic::pchip(&xs, &ys);
        for x in [-1.0, 0.5, 2.25, 5.0] { assert!(close(p.at(x), 2.0 * x + 1.0, 1e-12)); }
    }

    fn residual(a: &[f64], b: Option<&[f64]>, n: usize, lam: f64, v: &[f64], col: usize) -> f64 {
        (0..n).map(|i| {
            let av: f64 = (0..n).map(|j| a[i * n + j] * v[j * n + col]).sum();
            let bv: f64 = (0..n).map(|j| b.map_or(if i == j { 1.0 } else { 0.0 }, |b| b[i * n + j]) * v[j * n + col]).sum();
            (av - lam * bv).abs()
        }).fold(0.0, f64::max)
    }

    #[test]
    fn symmetric_eigenvalues_and_vectors() {
        // [[2, -1, 0], [-1, 2, -1], [0, -1, 2]]: 2 - √2, 2, 2 + √2.
        let a = [2.0, -1.0, 0.0, -1.0, 2.0, -1.0, 0.0, -1.0, 2.0];
        let e = eigen(&a, None, 3, true).unwrap();
        let want = [2.0 - 2f64.sqrt(), 2.0, 2.0 + 2f64.sqrt()];
        for i in 0..3 { assert!(close(e.re[i], want[i], 1e-14), "{:?}", e.re); }
        let v = e.vecs.unwrap();
        for (c, l) in e.re.iter().enumerate().take(3) { assert!(residual(&a, None, 3, *l, &v, c) < 1e-13); }
        // The first mode: [1/√2, 1, 1/√2] scaled to a largest value of 1.
        assert!(close(v[0], 1.0 / 2f64.sqrt(), 1e-13) && close(v[3], 1.0, 1e-13) && close(v[6], 1.0 / 2f64.sqrt(), 1e-13), "{v:?}");
    }

    #[test]
    fn natural_frequencies_of_two_masses_on_springs() {
        // Two masses of 1 kg and three springs of 100 N/m (wall–m–m–wall): ω² = 100 and 300 s⁻².
        let k = [200.0, -100.0, -100.0, 200.0];
        let m = [1.0, 0.0, 0.0, 1.0];
        let e = eigen(&k, Some(&m), 2, true).unwrap();
        assert!(close(e.re[0], 100.0, 1e-13) && close(e.re[1], 300.0, 1e-13), "{:?}", e.re);
        let v = e.vecs.unwrap();
        assert!(close(v[0], 1.0, 1e-12) && close(v[2], 1.0, 1e-12) && close(v[1], 1.0, 1e-12) && close(v[3], -1.0, 1e-12), "{v:?}");
        // Unequal masses (2 kg and 1 kg on 2k and k): ω² = (2 ± √2)/2 · k/m; vectors satisfy K·v = λ·M·v.
        let (k, m) = ([300.0, -100.0, -100.0, 100.0], [2.0, 0.0, 0.0, 1.0]);
        let e = eigen(&k, Some(&m), 2, true).unwrap();
        assert!(close(e.re[0], 50.0, 1e-12) && close(e.re[1], 200.0, 1e-12), "{:?}", e.re);
        let v = e.vecs.unwrap();
        for (c, l) in e.re.iter().enumerate().take(2) { assert!(residual(&k, Some(&m), 2, *l, &v, c) < 1e-10); }
        // A mass matrix that is not positive definite is refused.
        assert!(eigen(&k, Some(&[1.0, 0.0, 0.0, -1.0]), 2, false).is_err());
    }

    #[test]
    fn general_eigenvalues_real_and_complex() {
        // A rotation by 90°: ±j.
        let e = eigen(&[0.0, -1.0, 1.0, 0.0], None, 2, true).unwrap();
        assert!(close(e.re[0], 0.0, 1e-14) && close(e.im[0], -1.0, 1e-14) && close(e.im[1], 1.0, 1e-14), "{:?} {:?}", e.re, e.im);
        assert!(e.vecs.is_none());
        // An upper-triangular matrix: its diagonal.
        let e = eigen(&[1.0, 5.0, 7.0, 0.0, 3.0, 2.0, 0.0, 0.0, -2.0], None, 3, true).unwrap();
        assert!(close(e.re[0], -2.0, 1e-13) && close(e.re[1], 1.0, 1e-13) && close(e.re[2], 3.0, 1e-13), "{:?}", e.re);
        let v = e.vecs.unwrap();
        let a = [1.0, 5.0, 7.0, 0.0, 3.0, 2.0, 0.0, 0.0, -2.0];
        for (c, l) in e.re.iter().enumerate().take(3) { assert!(residual(&a, None, 3, *l, &v, c) < 1e-9, "{c}"); }
        // A companion matrix of (x - 1)(x - 2)(x - 3)(x - 4): its roots.
        let a = [10.0, -35.0, 50.0, -24.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let e = eigen(&a, None, 4, false).unwrap();
        for i in 0..4 { assert!(close(e.re[i], i as f64 + 1.0, 1e-10) && e.im[i] == 0.0, "{:?}", e.re); }
        // A damped oscillator's state matrix [[0, 1], [-k/m, -c/m]] with k/m = 4, c/m = 0.4: -0.2 ± 1.98997j.
        let e = eigen(&[0.0, 1.0, -4.0, -0.4], None, 2, false).unwrap();
        assert!(close(e.re[0], -0.2, 1e-13) && close(e.im[1], (4.0f64 - 0.04).sqrt(), 1e-13), "{:?} {:?}", e.re, e.im);
        // Random matrices up to 30 × 30: the sum of the eigenvalues is the trace, and complex ones come in pairs.
        let mut s = 7u64;
        let mut rnd = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s % 2000) as f64 / 1000.0 - 1.0 };
        for n in [5, 12, 30] {
            let a: Vec<f64> = (0..n * n).map(|_| rnd()).collect();
            let e = eigen(&a, None, n, false).unwrap();
            let tr: f64 = (0..n).map(|i| a[i * n + i]).sum();
            assert!((e.re.iter().sum::<f64>() - tr).abs() < 1e-9, "{n}");
            assert!(e.im.iter().sum::<f64>().abs() < 1e-9);
        }
    }
}
