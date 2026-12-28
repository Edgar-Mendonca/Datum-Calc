"""Accuracy batch 3: engineering formulas re-implemented from their sources (Incropera, ISO 5167-2, IEC 60909, Shigley)."""
import math, cmath
from scipy.optimize import brentq
from common import case, cases, run

# Heat transfer.
for i, (a, b) in enumerate([(40, 15), (30, 30), (5, 80), (0.1, 50)]):
    case(f"lmtd{i}", f"y = lmtd({a} K, {b} K)", (a - b) / math.log(a / b) if a != b else a, 1e-12)
def F(T1, T2, t1, t2):
    R, P = (T1 - T2) / (t2 - t1), (t2 - t1) / (T1 - t1); s = math.sqrt(R * R + 1)
    if abs(R - 1) < 1e-12: return s * P / (1 - P) / math.log((2 - P * (2 - s)) / (2 - P * (2 + s)))
    return s * math.log((1 - P) / (1 - P * R)) / ((R - 1) * math.log((2 - P * (R + 1 - s)) / (2 - P * (R + 1 + s))))
for i, q in enumerate([(150, 90, 20, 60), (100, 60, 20, 60), (200, 120, 30, 90), (90, 50, 10, 40)]):
    case(f"lmtdF{i}", f"y = lmtd_F({q[0]} degC, {q[1]} degC, {q[2]} degC, {q[3]} degC)", F(*q), 1e-10)
for i, (N, C) in enumerate([(0.5, 0.3), (2, 0.75), (3, 1), (5, 0), (1, 0.999999)]):
    case(f"effc{i}", f"y = eff_counter({N}, {C})", N / (1 + N) if C == 1 else (1 - math.exp(-N * (1 - C))) / (1 - C * math.exp(-N * (1 - C))), 1e-9)
    case(f"effp{i}", f"y = eff_parallel({N}, {C})", (1 - math.exp(-N * (1 + C))) / (1 + C), 1e-12)
    s = math.sqrt(1 + C * C); e = math.exp(-N * s)
    case(f"effs{i}", f"y = eff_shell({N}, {C})", 2 / (1 + C + s * (1 + e) / (1 - e)), 1e-12)
    if C > 0: case(f"effx{i}", f"y = eff_cross({N}, {C})", 1 - math.exp(N**0.22 / C * (math.exp(-C * N**0.78) - 1)), 1e-12)
for i, (eps, C) in enumerate([(0.5, 0.3), (0.8, 0.75), (0.6, 1), (0.9, 0)]):
    case(f"ntuc{i}", f"y = ntu_counter({eps}, {C})", eps / (1 - eps) if C == 1 else math.log((eps - 1) / (eps * C - 1)) / (C - 1), 1e-12)
    s = math.sqrt(1 + C * C); E = (2 / eps - (1 + C)) / s
    case(f"ntus{i}", f"y = ntu_shell({min(eps, 0.55)}, {C})", -math.log(((2 / min(eps, 0.55) - (1 + C)) / s - 1) / ((2 / min(eps, 0.55) - (1 + C)) / s + 1)) / s, 1e-12)
for i, (Re, Pr) in enumerate([(1e4, 0.7), (5e4, 5), (1e6, 100)]):
    case(f"dit{i}", f"y = nu_dittus({Re}, {Pr})", 0.023 * Re**0.8 * Pr**0.4, 1e-12)
    case(f"ditc{i}", f"y = nu_dittus({Re}, {Pr}, 0.3)", 0.023 * Re**0.8 * Pr**0.3, 1e-12)
for i, (Re, Pr) in enumerate([(3000, 0.7), (1e4, 5), (1e6, 100)]):
    f = (0.790 * math.log(Re) - 1.64) ** -2
    case(f"gni{i}", f"y = nu_gnielinski({Re}, {Pr})", (f / 8) * (Re - 1000) * Pr / (1 + 12.7 * math.sqrt(f / 8) * (Pr ** (2 / 3) - 1)), 1e-12)
for i, (Re, Pr) in enumerate([(10, 0.7), (1e4, 0.7), (1e5, 7), (1e6, 0.7)]):
    case(f"cyl{i}", f"y = nu_cyl({Re}, {Pr})", 0.3 + 0.62 * Re**0.5 * Pr**(1 / 3) / (1 + (0.4 / Pr)**(2 / 3))**0.25 * (1 + (Re / 282000)**(5 / 8))**(4 / 5), 1e-12)
for i, (Ra, Pr) in enumerate([(1e4, 0.7), (1e8, 0.7), (1e10, 7), (1e12, 0.7)]):
    case(f"vpl{i}", f"y = nu_vplate({Ra}, {Pr})", (0.825 + 0.387 * Ra**(1 / 6) / (1 + (0.492 / Pr)**(9 / 16))**(8 / 27))**2, 1e-12)
    case(f"hcy{i}", f"y = nu_hcyl({Ra}, {Pr})", (0.60 + 0.387 * Ra**(1 / 6) / (1 + (0.559 / Pr)**(9 / 16))**(8 / 27))**2, 1e-12)

# Pipe flow and flow measurement.
def colebrook(Re, rr):
    if Re <= 2300: return 64 / Re
    return brentq(lambda f: 1 / math.sqrt(f) + 2 * math.log10(rr / 3.7 + 2.51 / (Re * math.sqrt(f))), 1e-4, 1, xtol=1e-16)
for i, (Q, D, L, e, rho, mu) in enumerate([(10 / 3600, 0.05, 100, 5e-5, 1000, 1e-3), (1e-5, 0.02, 10, 0, 900, 0.1), (2.0, 0.6, 1000, 4.5e-5, 1.2, 1.8e-5)]):
    A = math.pi * D * D / 4; v = Q / A; Re = rho * v * D / mu; f = colebrook(Re, e / D)
    dp = f * L / D * rho * v * v / 2
    case(f"pdp{i}", f"y = pipe_dp({Q} m^3/s, {D} m, {L} m, {e} m, {rho} kg/m^3, {mu} Pa*s)", dp, 1e-9)
    case(f"pq{i}", f"y = pipe_q({dp} Pa, {D} m, {L} m, {e} m, {rho} kg/m^3, {mu} Pa*s)", Q, 1e-8)
    case(f"fh{i}", f"y = fhead({Q} m^3/s, {D} m, {L} m, {e} m, {mu / rho} m^2/s)", f * L / D * v * v / (2 * 9.80665), 1e-9)
case("ns", "y = ns(100 m^3/h, 30 m, 1450 rpm)", 2 * math.pi * 1450 / 60 * math.sqrt(100 / 3600) / (9.80665 * 30) ** 0.75, 1e-12)
case("nss", "y = nss(100 m^3/h, 4 m, 1450 rpm)", 2 * math.pi * 1450 / 60 * math.sqrt(100 / 3600) / (9.80665 * 4) ** 0.75, 1e-12)
def rhg(b, Re, D):
    L1 = L2 = 0.0254 / D; M2 = 2 * L2 / (1 - b); A = (19000 * b / Re) ** 0.8
    C = (0.5961 + 0.0261 * b**2 - 0.216 * b**8 + 0.000521 * (1e6 * b / Re) ** 0.7 + (0.0188 + 0.0063 * A) * b**3.5 * (1e6 / Re) ** 0.3
         + (0.043 + 0.080 * math.exp(-10 * L1) - 0.123 * math.exp(-7 * L1)) * (1 - 0.11 * A) * b**4 / (1 - b**4) - 0.031 * (M2 - 0.8 * M2**1.1) * b**1.3)
    if D < 0.07112: C += 0.011 * (0.75 - b) * (2.8 - D / 0.0254)
    return C
for i, (b, Re, D) in enumerate([(0.5, 1e5, 0.1), (0.3, 2e4, 0.05), (0.7, 1e7, 0.5), (0.6, 5e5, 0.06)]):
    case(f"oC{i}", f"y = orifice_C({b}, {Re}, {D} m)", rhg(b, Re, D), 1e-12)
for i, (b, dp, p1, k) in enumerate([(0.5, 20e3, 5e5, 1.4), (0.7, 50e3, 2e5, 1.3)]):
    case(f"oeps{i}", f"y = orifice_eps({b}, {dp} Pa, {p1} Pa, {k})", 1 - (0.351 + 0.256 * b**4 + 0.93 * b**8) * (1 - ((p1 - dp) / p1) ** (1 / k)), 1e-12)
for i, (d, D, dp, rho, mu) in enumerate([(0.05, 0.1, 20e3, 1000, 1e-3), (0.03, 0.06, 5e3, 850, 5e-3)]):
    b = d / D
    g = lambda m: m - rhg(b, 4 * m / (math.pi * mu * D), D) / math.sqrt(1 - b**4) * math.pi / 4 * d * d * math.sqrt(2 * dp * rho)
    case(f"om{i}", f"y = orifice_m({d} m, {D} m, {dp} Pa, {rho} kg/m^3, {mu} Pa*s)", brentq(g, 1e-6, 1e3, xtol=1e-15), 1e-9)
case("wave", "y = wavespeed(2.2 GPa, 1000 kg/m^3, 100 mm, 5 mm, 200 GPa)", math.sqrt(2.2e9 / 1000 / (1 + 2.2e9 * 0.1 / (200e9 * 0.005))), 1e-12)

# Electrical.
for i, (L, A, T) in enumerate([(100, 95, 20), (250, 2.5, 90), (1000, 300, -10)]):
    case(f"rcu{i}", f"y = r_cu({L} m, {A} mm^2, {T} degC)", L / (58 * A) * (1 + 0.00393 * (T - 20)), 1e-12)
    case(f"ral{i}", f"y = r_al({L} m, {A} mm^2, {T} degC)", 0.028264 * L / A * (1 + 0.00403 * (T - 20)), 1e-12)
I, L, R, X, pf = 120, 80, 0.193e-3, 0.08e-3, 0.85
case("vd3", f"y = vdrop3({I} A, {L} m, {R} ohm/m, {X} ohm/m, {pf})", math.sqrt(3) * I * L * (R * pf + X * math.sin(math.acos(pf))), 1e-12)
case("vd1", f"y = vdrop1({I} A, {L} m, {R} ohm/m, {X} ohm/m, {pf})", 2 * I * L * (R * pf + X * math.sin(math.acos(pf))), 1e-12)
case("qpfc", "y = q_pfc(100 kW, 0.7, 0.95)", 1e5 * (math.tan(math.acos(0.7)) - math.tan(math.acos(0.95))), 1e-12)
case("ztr", "y = z_tr(400 V, 1000 kVA, 6 %)", 0.06 * 400**2 / 1e6, 1e-12)
Z = complex(0.01, 0.05)
case("isc3", "y = isc3(400 V, (0.01 + 0.05j) ohm)", 1.1 * 400 / (math.sqrt(3) * abs(Z)), 1e-12)
case("isc3c", "y = isc3(400 V, (0.01 + 0.05j) ohm, 0.95)", 0.95 * 400 / (math.sqrt(3) * abs(Z)), 1e-12)
case("ipeak", "y = ipeak(10 kA, (0.01 + 0.05j) ohm)", (1.02 + 0.98 * math.exp(-3 * 0.2)) * math.sqrt(2) * 1e4, 1e-12)
case("smin", "y = s_min(10 kA, 0.5 s, 143)", math.sqrt(1e8 * 0.5) / 143 * 1e-6, 1e-12)
a = cmath.exp(2j * math.pi / 3)
Va, Vb, Vc = 230, 210 * cmath.exp(-2j * math.pi / 3 + 0.1j), 220 * cmath.exp(2j * math.pi / 3)
ph = lambda z: f"polar({abs(z)!r} V, {cmath.phase(z)!r} rad)"
case("symcomp", f"y = symcomp({ph(Va)}, {ph(Vb)}, {ph(Vc)})", [(Va + Vb + Vc) / 3, (Va + a * Vb + a * a * Vc) / 3, (Va + a * a * Vb + a * Vc) / 3], 1e-12, 1e-9)
case("phases", f"y = phases({ph(Va)}, {ph(Vb)}, {ph(Vc)})", [Va + Vb + Vc, Va + a * a * Vb + a * Vc, Va + a * Vb + a * a * Vc], 1e-12, 1e-9)
case("lline", "y = l_line(2 m, 10 mm)", 2e-7 * math.log(2 / (0.01 * math.exp(-0.25))), 1e-6)
case("cline", "y = c_line(2 m, 10 mm)", 2 * math.pi * 8.8541878128e-12 / math.log(2 / 0.01), 1e-6)
case("nsync", "y = n_sync(50 Hz, 4)", 2 * 50 / 4 * 2 * math.pi, 1e-12)

# Mechanical (Shigley).
for i, (sx, sy, t) in enumerate([(100, 40, 30), (-80, 20, 50), (0, 0, 70), (120, 120, 0)]):
    c, r = (sx + sy) / 2, math.hypot((sx - sy) / 2, t); s1, s2 = c + r, c - r
    case(f"vm{i}", f"y = vonmises({sx} MPa, {sy} MPa, {t} MPa)", math.sqrt(sx * sx - sx * sy + sy * sy + 3 * t * t) * 1e6, 1e-12)
    case(f"tr{i}", f"y = tresca({sx} MPa, {sy} MPa, {t} MPa)", max(abs(s1 - s2), abs(s1), abs(s2)) * 1e6, 1e-12)
    case(f"pr{i}", f"y = principal({sx} MPa, {sy} MPa, {t} MPa)", [s1 * 1e6, s2 * 1e6], 1e-12, 1e-3)
sa, sm, Se, Sut, Sy = 100, 150, 250, 600, 450
case("good", f"y = goodman({sa} MPa, {sm} MPa, {Se} MPa, {Sut} MPa)", 1 / (sa / Se + sm / Sut), 1e-12)
case("gerb", f"y = gerber({sa} MPa, {sm} MPa, {Se} MPa, {Sut} MPa)", 0.5 * (Sut / sm)**2 * sa / Se * (-1 + math.sqrt(1 + (2 * sm * Se / (Sut * sa))**2)), 1e-12)
case("sod", f"y = soderberg({sa} MPa, {sm} MPa, {Se} MPa, {Sy} MPa)", 1 / (sa / Se + sm / Sy), 1e-12)
def buck(E, I, A, L, K, Sy):
    r = math.sqrt(I / A); s = K * L / r; Cc = math.sqrt(2 * math.pi**2 * E / Sy)
    return math.pi**2 * E * I / (K * L)**2 if s >= Cc else A * (Sy - (Sy * s / (2 * math.pi))**2 / E)
for i, (L, K) in enumerate([(3, 1), (0.8, 0.7), (6, 2)]):
    case(f"buck{i}", f"y = buckling(200 GPa, 1000 cm^4, 50 cm^2, {L} m, {K}, 250 MPa)", buck(200e9, 1000e-8, 50e-4, L, K, 250e6), 1e-12)
for i, (pi_, po, a, b, r) in enumerate([(10, 0, 0.05, 0.1, 0.06), (30, 5, 0.02, 0.05, 0.05), (0, 10, 0.1, 0.2, 0.1)]):
    a2, b2 = a * a, b * b
    case(f"lh{i}", f"y = lame_hoop({pi_} MPa, {po} MPa, {a} m, {b} m, {r} m)", ((pi_ * a2 - po * b2) / (b2 - a2) + (pi_ - po) * a2 * b2 / ((b2 - a2) * r * r)) * 1e6, 1e-12, 1e-3)
    case(f"lr{i}", f"y = lame_radial({pi_} MPa, {po} MPa, {a} m, {b} m, {r} m)", ((pi_ * a2 - po * b2) / (b2 - a2) - (pi_ - po) * a2 * b2 / ((b2 - a2) * r * r)) * 1e6, 1e-12, 1e-3)
for i, (dl, d, di, do) in enumerate([(0.05e-3, 0.05, 0, 0.1), (0.03e-3, 0.04, 0.01, 0.07)]):
    case(f"pf{i}", f"y = press_fit({dl} m, {d} m, {di} m, {do} m, 200 GPa)", 200e9 * dl / (2 * d**3) * ((do**2 - d**2) * (d**2 - di**2) / (do**2 - di**2)), 1e-12)
case("l10b", "y = l10_ball(30 kN, 3 kN, 1500 rpm)", 10**3 * 1e6 / (1500 / 60), 1e-12)
case("l10r", "y = l10_roller(50 kN, 5 kN, 1450 rpm)", 10**(10 / 3) * 1e6 / (1450 / 60), 1e-12)
Y = [(12, .245), (13, .261), (14, .277), (15, .290), (16, .296), (17, .303), (18, .309), (19, .314), (20, .322), (21, .328), (22, .331), (24, .337), (26, .346), (28, .353), (30, .359),
     (34, .371), (38, .384), (43, .397), (50, .409), (60, .422), (75, .435), (100, .447), (150, .460), (300, .472), (400, .480)]
def lewisY(N):
    for (n0, y0), (n1, y1) in zip(Y, Y[1:]):
        if n0 <= N <= n1: return y0 + (y1 - y0) * (N - n0) / (n1 - n0)
for i, N in enumerate([12, 20, 23, 45, 100, 250]):
    case(f"lY{i}", f"y = lewis_Y({N})", lewisY(N), 1e-12)
    case(f"lew{i}", f"y = lewis(1 kN, 20 mm, 2 mm, {N})", 1000 / (0.02 * 0.002 * lewisY(N)), 1e-12)

run(cases, "acc3")
