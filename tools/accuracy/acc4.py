"""Accuracy batch 4: interpolation, systems of equations, curve fits."""
import math
import numpy as np
from scipy import optimize
from common import case, cases, run

vec = lambda v: "[" + ", ".join(repr(float(x)) for x in v) + "]"
rng = np.random.default_rng(5)
xs = np.sort(rng.uniform(0, 10, 12)); ys = rng.normal(size=12)
for i, q in enumerate([xs[0], xs[-1], 3.3, 7.77, (xs[3] + xs[4]) / 2]):
    case(f"interp{i}", [f"xs = {vec(xs)}", f"ys = {vec(ys)}", f"y = interp({float(q)!r}, xs, ys)"], np.interp(q, xs, ys), 1e-12, 1e-14)

f = lambda v: [v[0]**2 + v[1]**2 - 25, math.exp(v[0] / 3) - v[1]]
r = optimize.fsolve(f, [1, 1], xtol=1e-14)
case("solve2", ["solve p^2 + q^2 = 25, exp(p/3) = q for p = 1, q = 1", "y = p"], r[0], 1e-9)
g = lambda v: [v[0] + v[1] + v[2] - 6, v[0] * v[1] * v[2] - 6, v[0]**2 + v[1] - v[2] - 0]
r = optimize.fsolve(g, [0.5, 2.5, 3.5], xtol=1e-14)
case("solve3", ["solve a + b + c = 6, a*b*c = 6, a^2 + b - c = 0 for a = 0.5, b = 2.5, c = 3.5", "y = c"], r[2], 1e-9)
case("solve1", ["solve cos(u) = u for u = 1", "y = u"], optimize.brentq(lambda u: math.cos(u) - u, 0, 1, xtol=1e-16), 1e-12)

xd = np.linspace(0, 5, 20); yd = 2 + 0.5 * xd - 0.3 * xd**2 + 0.05 * rng.normal(size=20)
c = np.polyfit(xd, yd, 2)
case("fitpoly", [f"xd = {vec(xd)}", f"yd = {vec(yd)}", "fit F(z) = a + b*z + c*z^2 to xd, yd", "y = F(2.2)"], np.polyval(c, 2.2), 1e-10)
td = np.linspace(0, 4, 25); yd2 = 5 * np.exp(-td / 1.3) * (1 + 0.02 * rng.normal(size=25))
p, _ = optimize.curve_fit(lambda t, A, tau: A * np.exp(-t / tau), td, yd2, p0=[4, 1], xtol=1e-15, ftol=1e-15)
case("fitexp", [f"td = {vec(td)}", f"yd = {vec(yd2)}", "fit E(t) = A*exp(-t/tau) to td, yd for A = 4, tau = 1", "y = tau"], p[1], 1e-6)

run(cases, "acc4")
