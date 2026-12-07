//! Signal processing (0.2.12): sampled signals are vectors with units (a range of times, then a formula over it, or
//! a table column of measurements). Spectra (fft, the single-sided amplitude spectrum and its frequencies, the
//! dominant frequency), measures (rms, standard deviation, total harmonic distortion), filters (Butterworth low- and
//! high-pass by the bilinear transform, a general difference equation, a moving mean), convolution, the trapezoidal
//! integral and a Hann window. Units follow the signal: the spectrum of a current is in amperes.
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, Dim, NONE};
use std::f64::consts::PI;

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const TIME: Dim = [0, 0, 1, 0, 0, 0, 0, 0];
const FREQ: Dim = [0, 0, -1, 0, 0, 0, 0, 0];
/// The longest signal: about a million samples.
const MAX_N: usize = 1 << 20;
const MAX_ORDER: usize = 10;

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 15] = [
    ("fft(x)", "discrete Fourier transform of a sampled signal: a complex vector in the signal's units"),
    ("ifft(X)", "inverse transform: the signal back from its transform"),
    ("spectrum(x)", "single-sided amplitude spectrum: the amplitude of each frequency in freqs(x, fs), in the signal's units"),
    ("freqs(x, fs)", "the frequencies of spectrum(x) for a signal sampled at fs (a frequency, or the time step)"),
    ("fpeak(x, fs)", "the dominant frequency of a sampled signal, found between the spectrum's lines"),
    ("rms(x)", "root mean square of a signal, in its units"),
    ("std(x)", "sample standard deviation"),
    ("thd(x, fs, f1)", "total harmonic distortion: the harmonics of f1 over the fundamental, as a fraction"),
    ("lowpass(x, fs, fc)", "Butterworth low-pass filter, cut-off fc; lowpass(x, fs, fc, n) of order n (2 if not given)"),
    ("highpass(x, fs, fc)", "Butterworth high-pass filter, cut-off fc; highpass(x, fs, fc, n) of order n"),
    ("filter(b, a, x)", "the difference equation a₀y[k] + a₁y[k−1] + … = b₀x[k] + b₁x[k−1] + …"),
    ("movmean(x, n)", "moving mean over n samples, centred (fewer at the ends)"),
    ("conv(a, b)", "convolution of two vectors"),
    ("trapz(y, x)", "integral of y over x by the trapezoidal rule, with units: trapz(P, t) is an energy"),
    ("hann(n)", "Hann window of n points"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

/// A real signal: its samples and units; refused when complex, a matrix, an absolute temperature or too long.
fn signal(v: &Val, f: &str, at: Span) -> R<Vec<f64>> {
    if v.cx() { return fail(format!("{f} works on real samples: give a real vector (use abs or re first)."), at); }
    if v.mat() { return fail(format!("{f} works on a vector of samples, not a matrix."), at); }
    if v.abs { return fail(format!("{f} works on temperature differences, not temperatures in °C or °F: subtract a reference first."), at); }
    if v.v.len() > MAX_N { return fail(format!("{f} takes at most {MAX_N} samples."), at); }
    if v.v.iter().any(|x| !x.is_finite()) { return fail(format!("{f}: a sample is not finite."), at); }
    Ok(v.v.clone())
}

fn vector(v: Vec<f64>, dim: Dim) -> Val { Val { v, dim, vec: true, ..Default::default() } }

/// A frequency in cycles a second: an angular frequency (rad/s, rpm, 2π·50 Hz) is divided by 2π, as everywhere
/// on the sheet (314.2 rad/s is 50 Hz).
fn hz(v: &Val) -> f64 { if v.w || v.dim[7] != 0 { v.x() / (2.0 * PI) } else { v.x() } }

/// A number for a message: up to six figures, no trailing zeros.
fn num(x: f64) -> String { let t = format!("{:.6}", x); t.trim_end_matches('0').trim_end_matches('.').to_string() }

/// The signal is constant (to round-off): it has no frequencies to find.
fn constant(x: &[f64]) -> bool {
    let big = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let sd = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    sd.is_nan() || sd <= 1e-12 * big
}

/// The three-line place of a Hann-windowed tone around line k: δ = 2(m₊ − m₋)/(m₋ + 2m + m₊).
fn place(p: &[f64], k: usize) -> f64 {
    if k == 0 || k + 1 >= p.len() { return 0.0; }
    let (l, c, r) = (p[k - 1].sqrt(), p[k].sqrt(), p[k + 1].sqrt());
    if l + 2.0 * c + r > 0.0 { (2.0 * (r - l) / (l + 2.0 * c + r)).clamp(-1.0, 1.0) } else { 0.0 }
}

/// The sampling frequency, from a frequency or the time between samples.
fn rate(v: &Val, at: Span) -> R<f64> {
    if v.many() || v.cx() { return fail("The sampling rate is one value: a frequency such as 5 kHz, or the time step such as 0.2 ms.", at); }
    let fs = if units::same(&v.dim, &FREQ) { hz(v) } else if units::same(&v.dim, &TIME) { 1.0 / v.x() } else {
        return fail("The sampling rate is a frequency (5 kHz) or the time between samples (0.2 ms).", at);
    };
    if !(fs > 0.0 && fs.is_finite()) { return fail("The sampling rate must be above zero.", at); }
    Ok(fs)
}

// FFT: radix 2 in place, Bluestein's chirp for other lengths.
fn fft2(re: &mut [f64], im: &mut [f64], inv: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let ang = 2.0 * PI / len as f64 * if inv { 1.0 } else { -1.0 };
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (xr, xi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - xr; im[b] = im[a] - xi;
                re[a] += xr; im[a] += xi;
            }
        }
        len <<= 1;
    }
}

/// Σ x_k e^(∓2πi jk/n), forward (−) or inverse (+, not divided by n).
fn dft(re: &[f64], im: &[f64], inv: bool) -> (Vec<f64>, Vec<f64>) {
    let n = re.len();
    if n.is_power_of_two() { let (mut r, mut i) = (re.to_vec(), im.to_vec()); fft2(&mut r, &mut i, inv); return (r, i); }
    // Bluestein: jk = (j² + k² − (j − k)²)/2 turns the transform into a convolution, done by power-of-2 transforms.
    let m = (2 * n - 1).next_power_of_two();
    let sign = if inv { 1.0 } else { -1.0 };
    let w: Vec<(f64, f64)> = (0..n).map(|k| { let a = sign * PI * ((k as u128 * k as u128) % (2 * n as u128)) as f64 / n as f64; (a.cos(), a.sin()) }).collect();
    let (mut ar, mut ai) = (vec![0.0; m], vec![0.0; m]);
    for k in 0..n { ar[k] = re[k] * w[k].0 - im[k] * w[k].1; ai[k] = re[k] * w[k].1 + im[k] * w[k].0; }
    let (mut br, mut bi) = (vec![0.0; m], vec![0.0; m]);
    for k in 0..n { br[k] = w[k].0; bi[k] = -w[k].1; if k > 0 { br[m - k] = w[k].0; bi[m - k] = -w[k].1; } }
    fft2(&mut ar, &mut ai, false);
    fft2(&mut br, &mut bi, false);
    for k in 0..m { let (x, y) = (ar[k] * br[k] - ai[k] * bi[k], ar[k] * bi[k] + ai[k] * br[k]); ar[k] = x; ai[k] = y; }
    fft2(&mut ar, &mut ai, true);
    (0..n).map(|k| { let (x, y) = (ar[k] / m as f64, ai[k] / m as f64); (x * w[k].0 - y * w[k].1, x * w[k].1 + y * w[k].0) }).unzip()
}

/// Amplitudes of the single-sided spectrum: |X_k|·2/n, the mean and the Nyquist line once.
fn amplitudes(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let (re, im) = dft(x, &vec![0.0; n], false);
    (0..=n / 2).map(|k| re[k].hypot(im[k]) * if k == 0 || (n.is_multiple_of(2) && k == n / 2) { 1.0 } else { 2.0 } / n as f64).collect()
}

/// The power spectrum of a Hann-windowed signal (its periodic window, which spreads a line over three bins only).
fn hann_power(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let w: Vec<f64> = (0..n).map(|k| x[k] * (0.5 - 0.5 * (2.0 * PI * k as f64 / n as f64).cos())).collect();
    let (re, im) = dft(&w, &vec![0.0; n], false);
    (0..=n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}

/// A Butterworth filter as second-order sections [b0, b1, b2, a1, a2] (a0 = 1), by the bilinear transform with the
/// cut-off prewarped; low-pass with unit gain at 0, high-pass with unit gain at fs/2.
fn butterworth(order: usize, fc: f64, fs: f64, high: bool) -> Vec<[f64; 5]> {
    let k = 2.0 * fs;
    let wa = k * (PI * fc / fs).tan();
    let mut sos = vec![];
    // Poles of the prototype in the left half-plane, the upper of each pair (and −1 for an odd order).
    for i in 0..order / 2 {
        let th = PI * (2 * i + order + 1) as f64 / (2 * order) as f64;
        let p = (th.cos(), th.sin());
        // Analog pole: wa·p (low) or wa/p (high).
        let s = if high { let m = p.0 * p.0 + p.1 * p.1; (wa * p.0 / m, -wa * p.1 / m) } else { (wa * p.0, wa * p.1) };
        // Digital pole z = (k + s)/(k − s); the pair gives z² − 2Re(z)z + |z|².
        let (nr, ni, dr, di) = (k + s.0, s.1, k - s.0, -s.1);
        let d = dr * dr + di * di;
        let z = ((nr * dr + ni * di) / d, (ni * dr - nr * di) / d);
        let (a1, a2) = (-2.0 * z.0, z.0 * z.0 + z.1 * z.1);
        // Zeros at z = −1 (low) or z = 1 (high), a double one for each section; gain set at 0 or fs/2.
        let (b, at) = if high { ([1.0, -2.0, 1.0], -1.0) } else { ([1.0, 2.0, 1.0], 1.0) };
        let g = (1.0 + a1 * at + a2) / (b[0] + b[1] * at + b[2]);
        sos.push([b[0] * g, b[1] * g, b[2] * g, a1, a2]);
    }
    if order % 2 == 1 {
        let s = if high { wa / -1.0 } else { -wa };
        let z = (k + s) / (k - s);
        let a1 = -z;
        let (b, at) = if high { ([1.0, -1.0, 0.0], -1.0) } else { ([1.0, 1.0, 0.0], 1.0) };
        let g = (1.0 + a1 * at) / (b[0] + b[1] * at);
        sos.push([b[0] * g, b[1] * g, 0.0, a1, 0.0]);
    }
    sos
}

/// Second-order sections applied in turn (direct form II transposed), from rest.
fn sosfilt(sos: &[[f64; 5]], x: &[f64]) -> Vec<f64> {
    let mut y = x.to_vec();
    for s in sos {
        let (mut z1, mut z2) = (0.0, 0.0);
        for v in y.iter_mut() {
            let x0 = *v;
            let o = s[0] * x0 + z1;
            z1 = s[1] * x0 - s[3] * o + z2;
            z2 = s[2] * x0 - s[4] * o;
            *v = o;
        }
    }
    y
}

/// One of this module's functions, with its arguments worked out.
pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let r = work(f, a, at)?;
    if r.v.iter().chain(&r.im).any(|x| !x.is_finite()) { return fail(format!("{f}: the result is too large to give."), at); }
    Ok(r)
}

fn work(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: &[usize]| -> R<()> {
        if m.contains(&n) { Ok(()) } else { fail(format!("{f} takes {} value{}.", m.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" or "), if m == [1] { "" } else { "s" }), at) }
    };
    match f {
        "fft" | "ifft" => {
            want(&[1])?;
            let x = &a[0];
            if x.mat() { return fail(format!("{f} works on a vector, not a matrix."), at); }
            if x.abs { return fail(format!("{f} works on temperature differences, not temperatures in °C or °F."), at); }
            if x.v.len() > MAX_N { return fail(format!("{f} takes at most {MAX_N} samples."), at); }
            let im = if x.cx() { x.im.clone() } else { vec![0.0; x.v.len()] };
            let (mut r, mut i) = dft(&x.v, &im, f == "ifft");
            if f == "ifft" { let k = x.v.len() as f64; r.iter_mut().chain(i.iter_mut()).for_each(|v| *v /= k); }
            // Round-off against the largest value is zero: the transform of a real, even signal is real.
            let big = r.iter().zip(&i).fold(0.0f64, |m, (a, b)| m.max(a.hypot(*b)));
            for v in r.iter_mut().chain(i.iter_mut()) { if v.abs() <= 1e-12 * big { *v = 0.0; } }
            let cx = i.iter().any(|b| *b != 0.0);
            Ok(Val { v: r, im: if cx { i } else { vec![] }, dim: x.dim, vec: true, ..Default::default() })
        }
        "spectrum" => {
            want(&[1])?;
            let x = signal(&a[0], f, at)?;
            if x.len() < 2 { return fail("A spectrum needs at least 2 samples.", at); }
            Ok(vector(amplitudes(&x), a[0].dim))
        }
        "freqs" => {
            want(&[2])?;
            let len = a[0].v.len();
            if len < 2 { return fail("A spectrum needs at least 2 samples.", at); }
            let fs = rate(&a[1], at)?;
            Ok(vector((0..=len / 2).map(|k| k as f64 * fs / len as f64).collect(), FREQ))
        }
        "fpeak" => {
            want(&[2])?;
            let x = signal(&a[0], f, at)?;
            let fs = rate(&a[1], at)?;
            if x.len() < 8 { return fail("fpeak needs at least 8 samples.", at); }
            if constant(&x) { return fail("The signal is constant: it has no dominant frequency.", at); }
            let mean = x.iter().sum::<f64>() / x.len() as f64;
            let p = hann_power(&x.iter().map(|v| v - mean).collect::<Vec<_>>());
            // The largest line away from the mean; then its place between the lines.
            let k = (2..p.len()).max_by(|i, j| p[*i].total_cmp(&p[*j])).unwrap_or(1);
            // For a Hann-windowed tone the three lines around it give its place exactly (away from 0 and fs/2,
            // where the tone's mirror image overlaps it).
            let d = place(&p, k);
            Ok(Val::num((k as f64 + d) * fs / x.len() as f64, FREQ))
        }
        "rms" | "std" => {
            want(&[1])?;
            // The spread of temperatures is a temperature difference.
            let x = if f == "std" && a[0].abs { signal(&Val { abs: false, ..a[0].clone() }, f, at)? } else { signal(&a[0], f, at)? };
            let m = x.len() as f64;
            if f == "std" && x.len() < 2 { return fail("std needs at least 2 values.", at); }
            if x.is_empty() { return fail("rms needs at least 1 value.", at); }
            // Scaled by the largest value, so values near the largest number there is do not overflow.
            let big = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let k = if big > 0.0 { big } else { 1.0 };
            let v = if f == "rms" { k * (x.iter().map(|v| (v / k).powi(2)).sum::<f64>() / m).sqrt() } else {
                let mean = x.iter().map(|v| v / k).sum::<f64>() / m;
                k * (x.iter().map(|v| (v / k - mean).powi(2)).sum::<f64>() / (m - 1.0)).sqrt()
            };
            Ok(Val::num(v, a[0].dim))
        }
        "thd" => {
            want(&[3])?;
            let x = signal(&a[0], f, at)?;
            let fs = rate(&a[1], at)?;
            let f1 = &a[2];
            if !units::same(&f1.dim, &FREQ) || f1.many() || f1.cx() { return fail("The fundamental is a frequency, such as 50 Hz.", at); }
            let len = x.len() as f64;
            let f1 = hz(f1);
            let bin = f1 * len / fs;
            if bin.is_nan() || bin < 7.0 { return fail("The signal holds too few cycles of the fundamental: give at least 7 (better 10 or more).", at); }
            if f1 >= fs / 2.0 { return fail("The fundamental is above half the sampling rate: sample faster.", at); }
            if constant(&x) { return fail("The signal is constant: it has nothing at the fundamental frequency.", at); }
            let mean = x.iter().sum::<f64>() / len;
            let p = hann_power(&x.iter().map(|v| v - mean).collect::<Vec<_>>());
            let peak = |lo: f64, hi: f64| (lo.floor().max(1.0) as usize..=(hi.ceil() as usize).min(p.len() - 1)).max_by(|i, j| p[*i].total_cmp(&p[*j]));
            // The fundamental: the largest line within 5 % (and 2 lines) of f1, placed between the lines; each
            // harmonic at its multiple of that place. The window spreads a line over ±3 lines.
            let Some(k1) = peak(bin * 0.95 - 2.0, bin * 1.05 + 2.0) else { return fail("The signal has nothing at the fundamental frequency.", at) };
            let b1 = k1 as f64 + place(&p, k1);
            let line = |k: usize| (k.saturating_sub(3).max(1)..=(k + 3).min(p.len() - 1)).map(|j| p[j]).sum::<f64>();
            let p1 = line(k1);
            let total: f64 = p[1..].iter().sum();
            if p1.is_nan() || p1 <= 1e-12 * total { return fail("The signal has nothing at the fundamental frequency.", at); }
            let harm: f64 = (2..=50).map(|h| h as f64 * b1).take_while(|c| *c + 3.0 < p.len() as f64).map(|c| line(c.round() as usize)).sum();
            Ok(Val::plain((harm / p1).sqrt()))
        }
        "lowpass" | "highpass" => {
            want(&[3, 4])?;
            let x = signal(&a[0], f, at)?;
            let fs = rate(&a[1], at)?;
            let fc = &a[2];
            if !units::same(&fc.dim, &FREQ) || fc.many() || fc.cx() { return fail("The cut-off is a frequency, such as 100 Hz.", at); }
            let fcz = hz(fc);
            if !(fcz > 0.0 && fcz < fs / 2.0) { return fail(format!("The cut-off must be between 0 and half the sampling rate ({} Hz).", num(fs / 2.0)), at); }
            let order = match a.get(3) {
                Some(o) if !o.many() && units::is_none(&o.dim) && o.x().fract() == 0.0 && (1.0..=MAX_ORDER as f64).contains(&o.x()) => o.x() as usize,
                Some(_) => return fail(format!("The order is a whole number from 1 to {MAX_ORDER}."), at),
                None => 2,
            };
            Ok(vector(sosfilt(&butterworth(order, fcz, fs, f == "highpass"), &x), a[0].dim))
        }
        "filter" => {
            want(&[3])?;
            let (b, c) = (&a[0], &a[1]);
            for v in [b, c] { if v.cx() || v.mat() || !units::is_none(&v.dim) { return fail("The coefficients b and a are plain numbers.", at); } }
            if c.x() == 0.0 || !c.x().is_finite() { return fail("The first of a must not be zero.", at); }
            if b.v.len() > 1000 || c.v.len() > 1000 { return fail("filter takes at most 1,000 coefficients.", at); }
            let x = signal(&a[2], f, at)?;
            // A pole outside the unit circle makes the output grow without limit, however short the signal.
            if c.v.len() > 1 && crate::dynsys::roots(&c.v.iter().rev().cloned().collect::<Vec<_>>()).iter().any(|z| z.0.hypot(z.1) > 1.0 + 1e-9) {
                return fail("The filter is unstable: a root of a lies outside the unit circle, so its output grows without limit.", at);
            }
            let a0 = c.x();
            let (bb, aa): (Vec<f64>, Vec<f64>) = (b.v.iter().map(|v| v / a0).collect(), c.v.iter().map(|v| v / a0).collect());
            let m = bb.len().max(aa.len());
            let mut z = vec![0.0; m];
            let mut y = Vec::with_capacity(x.len());
            for &x0 in &x {
                let o = bb.first().copied().unwrap_or(0.0) * x0 + z[0];
                for i in 1..m {
                    z[i - 1] = bb.get(i).copied().unwrap_or(0.0) * x0 - aa.get(i).copied().unwrap_or(0.0) * o + if i < m - 1 { z[i] } else { 0.0 };
                }
                if m == 1 { z[0] = 0.0; }
                y.push(o);
            }
            if y.iter().any(|v| !v.is_finite()) { return fail("The filter's output grows without limit: it is unstable.", at); }
            Ok(vector(y, a[2].dim))
        }
        "movmean" => {
            want(&[2])?;
            let x = signal(&a[0], f, at)?;
            let w = &a[1];
            if w.many() || !units::is_none(&w.dim) || w.x().fract() != 0.0 || w.x() < 1.0 { return fail("The window is a whole number of samples, 1 or more.", at); }
            let w = w.x().min((2 * x.len() + 1) as f64) as usize;
            let (before, after) = (w / 2, (w - 1) / 2);
            let mut pre = vec![0.0; x.len() + 1];
            for (i, v) in x.iter().enumerate() { pre[i + 1] = pre[i] + v; }
            Ok(vector((0..x.len()).map(|i| { let (lo, hi) = (i.saturating_sub(before), (i + after + 1).min(x.len())); (pre[hi] - pre[lo]) / (hi - lo) as f64 }).collect(), a[0].dim))
        }
        "conv" => {
            want(&[2])?;
            let (x, y) = (signal(&a[0], f, at)?, signal(&a[1], f, at)?);
            if x.is_empty() || y.is_empty() { return fail("conv needs two vectors with values.", at); }
            if x.len().saturating_mul(y.len()) > 50_000_000 { return fail("conv of vectors this long is too much work: shorten one.", at); }
            let mut out = vec![0.0; x.len() + y.len() - 1];
            for (i, p) in x.iter().enumerate() { for (j, q) in y.iter().enumerate() { out[i + j] += p * q; } }
            Ok(vector(out, units::mul(&a[0].dim, &a[1].dim)))
        }
        "trapz" => {
            want(&[2])?;
            let (y, x) = (signal(&a[0], f, at)?, signal(&a[1], f, at)?);
            if y.len() != x.len() { return fail(format!("trapz needs y and x of the same length ({} and {}).", y.len(), x.len()), at); }
            if y.len() < 2 { return fail("trapz needs at least 2 points.", at); }
            let s: f64 = (1..y.len()).map(|i| (x[i] - x[i - 1]) * (y[i] + y[i - 1]) / 2.0).sum();
            Ok(Val::num(s, units::mul(&a[0].dim, &a[1].dim)))
        }
        "hann" => {
            want(&[1])?;
            let m = &a[0];
            if m.many() || !units::is_none(&m.dim) || m.x().fract() != 0.0 || !(1.0..=MAX_N as f64).contains(&m.x()) { return fail(format!("hann(n) takes a whole number of points, 1 to {MAX_N}."), at); }
            let m = m.x() as usize;
            Ok(vector((0..m).map(|k| if m == 1 { 1.0 } else { 0.5 - 0.5 * (2.0 * PI * k as f64 / (m - 1) as f64).cos() }).collect(), NONE))
        }
        _ => fail(format!("{f} is not a signal-processing function."), at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transforms_agree_with_the_sum() {
        // Bluestein (n = 12, 1000) and radix 2 (n = 16) against the plain sum.
        for n in [12usize, 16, 1000] {
            let x: Vec<f64> = (0..n).map(|k| ((k * 7 + 3) % 11) as f64 - 5.0).collect();
            let (r, i) = dft(&x, &vec![0.0; n], false);
            for j in [0, 1, n / 3, n - 1] {
                let (sr, si) = (0..n).fold((0.0, 0.0), |s, k| { let a = -2.0 * PI * (j * k % n) as f64 / n as f64; (s.0 + x[k] * a.cos(), s.1 + x[k] * a.sin()) });
                assert!((r[j] - sr).abs() < 1e-9 * n as f64 && (i[j] - si).abs() < 1e-9 * n as f64, "{n} {j}");
            }
            let (br, bi) = dft(&r, &i, true);
            assert!(br.iter().zip(&x).all(|(a, b)| (a / n as f64 - b).abs() < 1e-9) && bi.iter().all(|v| v.abs() < 1e-8 * n as f64));
        }
    }
}
