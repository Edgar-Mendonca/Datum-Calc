"""Accuracy batch 2: calculus, roots, linear algebra, ODEs, optimisation, signals, transfer functions."""
import math, random, subprocess
import numpy as np
import mpmath as mp
from scipy import signal as ss, integrate, optimize

BIN = str(__import__("pathlib").Path(__file__).resolve().parents[2] / "target/release/examples/acc")
cases = []
def case(id, lines, ref, rtol=1e-9, atol=0.0, sort=False):
    cases.append((id, lines if isinstance(lines, list) else [lines], ref, rtol, atol, sort))
vec = lambda v: "[" + ", ".join(repr(float(x)) for x in v) + "]"
mat = lambda m: "[" + ", ".join("[" + ", ".join(repr(float(x)) for x in row) + "]" for row in m) + "]"
rng = np.random.default_rng(11)

# Integrals (against mpmath) and derivatives.
mp.mp.dps = 30
for i, (f, a, b, g) in enumerate([("exp(-x^2)", 0, 3, lambda x: mp.exp(-x**2)), ("sin(x)/x", 1e-9, 50, lambda x: mp.sin(x) / x), ("1/sqrt(x)", 0, 1, lambda x: 1 / mp.sqrt(x)),
                                  ("x^10", 0, 2, lambda x: x**10), ("1/(1 + x^2)", -1000, 1000, lambda x: 1 / (1 + x**2)), ("abs(x - 0.3)", 0, 1, lambda x: abs(x - mp.mpf("0.3"))),
                                  ("ln(x)", 0, 1, mp.ln), ("cos(50*x)", 0, 3.141592653589793, lambda x: mp.cos(50 * x)), ("exp(x)", -50, 5, mp.exp), ("sqrt(1 - x^2)", -1, 1, lambda x: mp.sqrt(1 - x**2)),
                                  ("1/x", 1, 1e6, lambda x: 1 / x), ("x*exp(-x)", 0, 100, lambda x: x * mp.exp(-x))]):
    ref = float(mp.quad(g, [a, 0.3, b] if "0.3" in f else [a, (a + b) / 2, b] if f != "cos(50*x)" else mp.linspace(a, b, 40)))
    case(f"int{i}", f"y = integral({f}, x, {a!r}, {b!r})", ref, 1e-9, 1e-12)
case("int_units", "y = integral(x^2, x, 0 m, 3 m)", 9.0)
case("int_nested", "y = integral(integral(x*z, x, 0, z), z, 0, 2)", 2.0, 1e-9)
for i, (f, x0, n, ref) in enumerate([("sin(x)", 1, 1, math.cos(1)), ("sin(x)", 1, 2, -math.sin(1)), ("sin(x)", 1, 3, -math.cos(1)), ("sin(x)", 1, 4, math.sin(1)),
                                     ("exp(x)", 10, 1, math.exp(10)), ("x^0.5", 1e-4, 1, 0.5 / math.sqrt(1e-4)), ("ln(x)", 1e5, 1, 1e-5), ("x^3", 2, 2, 12.0), ("1/x", 0.01, 1, -1e4)]):
    case(f"der{i}", f"y = derivative({f}, x, {x0!r}, {n})", ref, 1e-6 if n <= 2 else 1e-4)

# Polynomial roots against numpy (sorted by real then imaginary part).
for i in range(8):
    deg = int(rng.integers(2, 9))
    c = rng.normal(size=deg + 1)
    r = np.roots(c[::-1])
    case(f"roots{i}", f"y = polyroots({vec(c)})", sorted(r, key=lambda z: (round(z.real, 6), z.imag)), 1e-8, 1e-10, True)
w = np.poly(np.arange(1, 9))[::-1]
case("roots_wilk8", f"y = polyroots({vec(w)})", list(range(1, 9)), 1e-7, 0, True)
case("roots_double", "y = polyroots([1, -2, 1])", [1.0, 1.0], 1e-7, 1e-7, True)

# Linear algebra against numpy.
for n in [2, 3, 5, 8]:
    A = rng.normal(size=(n, n)); b = rng.normal(size=n)
    case(f"det{n}", [f"A = {mat(A)}", "y = det(A)"], np.linalg.det(A), 1e-11)
    case(f"lsolve{n}", [f"A = {mat(A)}", f"b = {vec(b)}", "y = lsolve(A, b)"], np.linalg.solve(A, b), 1e-10)
    case(f"inv{n}", [f"A = {mat(A)}", "y = inv(A)"], np.linalg.inv(A).ravel(), 1e-10)
H = np.array([[1 / (i + j + 1) for j in range(6)] for i in range(6)])
case("lsolve_hilbert6", [f"A = {mat(H)}", f"b = {vec(H.sum(1))}", "y = lsolve(A, b)"], np.ones(6), 1e-6)

# ODEs against closed forms and solve_ivp.
case("ode_gauss", ["ode u' = -2*u*t/(1 s^2) for t in 0 .. 2 s from u = 1", "y = u(2 s)"], math.exp(-4), 1e-7)
case("ode_osc", ["ode q'' = -q/(1 s^2) for t in 0 .. 20 s from q = 1, q' = 0", "y = q(20 s)"], math.cos(20), 1e-6)
case("ode_stiff", ["ode u' = -1000*(u - cos(t/(1 s)))/(1 s) for t in 0 .. 1 s from u = 0", "y = u(1 s)"],
     integrate.solve_ivp(lambda t, u: -1000 * (u - np.cos(t)), (0, 1), [0], method="Radau", rtol=1e-12, atol=1e-14).y[0, -1], 1e-6)
vdp = integrate.solve_ivp(lambda t, z: [z[1], 5 * (1 - z[0]**2) * z[1] - z[0]], (0, 10), [2, 0], method="Radau", rtol=1e-12, atol=1e-12)
case("ode_vdp", ["ode p'' = (5*(1 - p^2)*p'*(1 s) - p)/(1 s^2) for t in 0 .. 10 s from p = 2, p' = 0", "y = p(10 s)"], vdp.y[0, -1], 1e-5)
lor = integrate.solve_ivp(lambda t, z: [10 * (z[1] - z[0]), z[0] * (28 - z[2]) - z[1], z[0] * z[1] - 8 / 3 * z[2]], (0, 2), [1, 1, 1], rtol=1e-12, atol=1e-12)
case("ode_lorenz", ["ode a' = 10*(b - a)/(1 s), b' = (a*(28 - c) - b)/(1 s), c' = (a*b - 8/3*c)/(1 s) for t in 0 .. 2 s from a = 1, b = 1, c = 1", "y = c(2 s)"], lor.y[2, -1], 1e-5)

# Optimisation against scipy from the same starts.
him = lambda v: (v[0]**2 + v[1] - 11)**2 + (v[0] + v[1]**2 - 7)**2
for i, g in enumerate([(0, 0), (-3, 3), (-3, -3), (3, -2)]):
    r = optimize.minimize(him, g, method="BFGS", options={"gtol": 1e-12})
    case(f"him{i}", [f"minimize (p^2 + q - 11)^2 + (p + q^2 - 7)^2 for p = {g[0]}, q = {g[1]}", "y = p"], r.x[0], 1e-7, 1e-9)
r = optimize.minimize(lambda v: v[0]**2 + v[1]**2, [2, 1], constraints=[{"type": "ineq", "fun": lambda v: v[0] + v[1] - 1}], method="SLSQP", options={"ftol": 1e-14})
case("opt_ineq", ["minimize p^2 + q^2 for p = 2, q = 1 with p + q >= 1", "y = p"], r.x[0], 1e-7)
case("opt_range", ["minimize x^4 - 3*x^3 + 2 for x in -2 .. 4", "y = x"], 9 / 4, 1e-8)

# Signals: spectra, measures, filters against numpy/scipy.
fs, N = 1000.0, 256
t = np.arange(N) / fs
x = 1.5 * np.sin(2 * np.pi * 50 * t) + 0.3 * np.sin(2 * np.pi * 120 * t + 0.4) + 0.2 + 0.05 * rng.normal(size=N)
X = f"x = {vec(x)}"
case("fft", [X, "y = fft(x)"], np.fft.fft(x), 1e-9, 1e-9)
case("ifft", [X, "y = re(ifft(fft(x)))"], x, 1e-9, 1e-12)
case("rms", [X, "y = rms(x)"], np.sqrt(np.mean(x**2)), 1e-12)
case("std", [X, "y = std(x)"], np.std(x, ddof=1), 1e-12)
case("trapz", [X, "n = 0 .. 255", "y = trapz(x, n)"], np.trapezoid(x, np.arange(N)), 1e-12)
case("conv", ["y = conv([1, 2, 3], [0.5, -1, 4, 2])"], np.convolve([1, 2, 3], [0.5, -1, 4, 2]), 1e-14)
case("hann", ["y = hann(9)"], np.hanning(9), 1e-14, 1e-16)
case("freqs", [X, "y = freqs(x, 1 kHz)"], np.arange(N // 2 + 1) * fs / N, 1e-12)
case("fpeak", [X, "y = fpeak(x, 1 kHz)"], 50.0, 2e-3)
def movmean(v, w):
    b, a = w // 2, (w - 1) // 2
    return [np.mean(v[max(0, k - b):min(len(v), k + a + 1)]) for k in range(len(v))]
case("movmean5", [X, "y = movmean(x, 5)"], movmean(x, 5), 1e-12)
case("movmean4", [X, "y = movmean(x, 4)"], movmean(x, 4), 1e-12)
for kind in ["low", "high"]:
    for order, fc in [(2, 100), (4, 80), (5, 200), (10, 300)]:
        sos = ss.butter(order, fc, btype=kind, fs=fs, output="sos")
        case(f"{kind}pass{order}_{fc}", [X, f"y = {kind}pass(x, 1 kHz, {fc} Hz, {order})"], ss.sosfilt(sos, x), 1e-8, 1e-10)
bb, aa = [0.2, 0.3], [1, -0.5, 0.1]
case("filter", [X, f"y = filter({vec(bb)}, {vec(aa)}, x)"], ss.lfilter(bb, aa, x), 1e-12, 1e-14)
a2 = 2 * np.abs(np.fft.rfft(x)) / N; a2[0] /= 2
if N % 2 == 0: a2[-1] /= 2
case("spectrum", [X, "y = spectrum(x)"], a2, 1e-9, 1e-12)

# Transfer functions: a second-order system without zeros, and a loop gain with a type-1 plant.
G = "G(s) = 10/(s^2 + 2*s + 10)"
zeta, wn = 1 / math.sqrt(10), math.sqrt(10)
case("poles", [G, "y = poles(G)"], [complex(-1, -3), complex(-1, 3)], 1e-12, 1e-12, True)
case("dcgain", [G, "y = dcgain(G)"], 1.0, 1e-14)
case("wn", [G, "y = wn(G)"], wn, 1e-12)
case("zeta", [G, "y = zeta(G)"], zeta, 1e-12)
case("overshoot", [G, "y = overshoot(G)"], math.exp(-zeta * math.pi / math.sqrt(1 - zeta**2)), 1e-6)
case("peaktime", [G, "y = peaktime(G)"], math.pi / 3, 1e-6)
sys = ss.lti([10], [1, 2, 10])
tt = np.linspace(0, 10, 200001)
_, yy = ss.step(sys, T=tt)
for tq in [0.3, 1.0, 2.5]:
    case(f"step{tq}", [G, f"y = step(G, {tq} s)"], float(np.interp(tq, tt, yy)), 1e-7)
_, yi = ss.impulse(sys, T=tt)
case("impulse1", [G, "y = impulse(G, 1 s)"], float(np.interp(1.0, tt, yi)), 1e-6)
case("risetime", [G, "y = risetime(G)"], tt[np.argmax(yy >= 0.9)] - tt[np.argmax(yy >= 0.1)], 1e-4)
case("settling", [G, "y = settling(G)"], tt[np.where(np.abs(yy - 1) > 0.02)[0][-1]], 1e-4)
L = "L(s) = 10/(s*(s + 1)*(s + 5))"
Lf = lambda w: 10 / (1j * w * (1j * w + 1) * (1j * w + 5))
wgc = optimize.brentq(lambda w: abs(Lf(w)) - 1, 1e-3, 100, xtol=1e-15)
wpc = optimize.brentq(lambda w: np.angle(Lf(w)) - math.pi if np.angle(Lf(w)) > 0 else np.angle(Lf(w)) + math.pi, 0.5, 10, xtol=1e-15)
wpc = math.sqrt(5)
case("wgc", [L, "y = wgc(L)"], wgc, 1e-9)
case("wpc", [L, "y = wpc(L)"], wpc, 1e-9)
case("gm", [L, "y = gm(L)"], 1 / abs(Lf(wpc)), 1e-9)
case("pm", [L, "y = pm(L)"], math.pi + np.angle(Lf(wgc)), 1e-9)

def run(cases):
    text = "".join(f"### {c[0]}\n" + "\n".join(c[1]) + "\n" for c in cases)
    out = subprocess.run([BIN], input=text, capture_output=True, text=True).stdout
    got = {l.split("\t")[0]: l.split("\t")[1:] for l in out.splitlines()}
    bad = 0
    for id, lines, ref, rt, at, srt in cases:
        g = got.get(id)
        if g is None or g[0] != "OK":
            bad += 1; print(f"ERROR {id}: {lines[-1][:90]} -> {g}"); continue
        re_ = [float(v) for v in g[1].split(",") if v]
        im_ = [float(v) for v in g[2].split(",") if v] if len(g) > 2 and g[2] else [0.0] * len(re_)
        v = np.array(re_) + 1j * np.array(im_)
        r = np.atleast_1d(np.array(ref, dtype=complex))
        if srt: v = np.array(sorted(v, key=lambda z: (round(z.real, 6), z.imag)))
        if v.shape != r.shape:
            bad += 1; print(f"SHAPE {id}: got {len(v)} want {len(r)}"); continue
        err = np.abs(v - r); lim = rt * np.abs(r) + at
        if not np.all(err <= lim):
            k = int(np.argmax(err - lim)); bad += 1
            print(f"OFF   {id}: {lines[-1][:90]}\n      entry {k}: got {v[k]} want {r[k]} rel {err[k] / max(abs(r[k]), 1e-300):.2e} (tol {rt:g})")
    print(f"{len(cases) - bad} of {len(cases)} within tolerance")

run(cases)
