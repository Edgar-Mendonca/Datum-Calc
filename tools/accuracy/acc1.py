"""Accuracy batch 1: elementary and special functions, water and steam, gases, moist air, friction factor."""
import math, random, subprocess, sys
import mpmath as mp
from iapws import IAPWS97
from iapws._iapws import _Sublimation_Pressure
import CoolProp.CoolProp as CP
from scipy.optimize import brentq

BIN = str(__import__("pathlib").Path(__file__).resolve().parents[2] / "target/release/examples/acc")
cases = []  # (id, lines, ref (float or None), rtol, atol)
def case(id, lines, ref, rtol=1e-12, atol=0.0):
    cases.append((id, lines if isinstance(lines, list) else [lines], ref, rtol, atol))

random.seed(7)
mp.mp.dps = 30
# Elementary functions over wide ranges, against mpmath.
fns = {"sqrt": (mp.sqrt, (0, 1e6)), "cbrt": (lambda x: mp.sign(x) * mp.cbrt(abs(x)), (-1e6, 1e6)), "exp": (mp.exp, (-700, 700)), "ln": (mp.ln, (1e-300, 1e300)), "log": (mp.log10, (1e-300, 1e300)),
       "sin": (mp.sin, (-1e4, 1e4)), "cos": (mp.cos, (-1e4, 1e4)), "tan": (mp.tan, (-1.5, 1.5)), "asin": (mp.asin, (-1, 1)), "acos": (mp.acos, (-1, 1)), "atan": (mp.atan, (-1e6, 1e6)),
       "sinh": (mp.sinh, (-700, 700)), "cosh": (mp.cosh, (-700, 700)), "tanh": (mp.tanh, (-20, 20)), "erf": (mp.erf, (-6, 6)), "erfc": (mp.erfc, (-6, 26))}
for f, (g, (lo, hi)) in fns.items():
    for k in range(12):
        x = random.uniform(lo, hi) if f not in ("ln", "log") else 10 ** random.uniform(-300, 300)
        if f in ("sin", "cos", "tan", "asin", "acos", "atan"):  # plain numbers are radians
            pass
        r = float(g(mp.mpf(x)))
        case(f"{f}{k}", f"y = {f}({x!r})", r, 1e-13 if f not in ("erf", "erfc") else 1e-13, 1e-300 if f != "erfc" else 1e-300)
for k in range(10):
    a, b = random.uniform(-1e3, 1e3), random.uniform(-1e3, 1e3)
    case(f"atan2_{k}", f"y = atan2({a!r}, {b!r})", math.atan2(a, b), 1e-14)
    case(f"hypot_{k}", f"y = hypot({a!r}, {b!r})", math.hypot(a, b), 1e-14)
case("tiny_erfc", "y = erfc(25)", float(mp.erfc(25)), 1e-12)

# Water and steam (IAPWS-IF97), all regions; T in K, p in MPa; Calc works in SI (Pa, J/kg).
pts = [(300, 0.1), (300, 50), (450, 1), (500, 20), (373.1, 0.101325), (600, 15), (640, 25), (650, 30), (700, 40), (800, 10), (1000, 1), (1200, 50), (1500, 10), (2000, 20), (275, 100), (623.15, 16.53)]
for i, (T, p) in enumerate(pts):
    w = IAPWS97(T=T, P=p)
    for f, ref, rt in [("rho", w.rho, 1e-8), ("h", w.h * 1e3, 1e-8), ("s", w.s * 1e3, 1e-8), ("cp", w.cp * 1e3, 1e-7), ("cv", w.cv * 1e3, 1e-7), ("w", w.w, 1e-7), ("u", w.u * 1e3, 1e-8),
                       ("mu", w.mu, 1e-5), ("k", w.k, 1e-4)]:
        case(f"water_{f}_{i}", f"y = water_{f}({T} K, {p} MPa)", ref, rt)
# Backward: T from (p, h) and (p, s), quality, saturation.
for i, (T, p) in enumerate([(300, 1), (450, 2), (700, 10), (900, 5), (1100, 30), (650, 25)]):
    w = IAPWS97(T=T, P=p)
    case(f"water_T_ph_{i}", f"y = water_T({p} MPa, {w.h} kJ/kg)", T, 1e-6)
    case(f"water_h_ps_{i}", f"y = water_h({p} MPa, {w.s} kJ/(kg*K))", w.h * 1e3, 1e-6)
for i, p in enumerate([0.001, 0.01, 0.1, 1, 5, 10, 20, 22]):
    s = IAPWS97(P=p, x=0.5)
    case(f"water_Tsat_{i}", f"y = water_Tsat({p} MPa)", s.T, 1e-9)
    case(f"water_h_px_{i}", f"y = water_h({p} MPa, 0.5)", s.h * 1e3, 1e-8)
    case(f"water_x_{i}", f"y = water_x({p} MPa, {s.h} kJ/kg)", 0.5, 1e-6)
for i, T in enumerate([273.16, 300, 373.15, 500, 600, 640]):
    case(f"water_psat_{i}", f"y = water_psat({T} K)", IAPWS97(T=T, x=0).P * 1e6, 1e-9)
    case(f"water_sigma_{i}", f"y = water_sigma({T} K)", IAPWS97(T=T, x=0).sigma, 1e-6)

# Ideal gases: specific heat, viscosity, conductivity against CoolProp at low pressure.
gas = {"air": "Air", "N2": "Nitrogen", "O2": "Oxygen", "Ar": "Argon", "CO2": "CarbonDioxide", "H2": "Hydrogen", "He": "Helium", "CH4": "Methane"}
for g, cp_name in gas.items():
    for T in [250, 300, 500, 1000]:
        p = 1e4  # low pressure, close to the ideal gas
        try:
            case(f"gas_cp_{g}_{T}", f"y = gas_cp({g}, {T} K)", CP.PropsSI("Cp0mass", "T", T, "P", p, cp_name), 0.01)
            case(f"gas_mu_{g}_{T}", f"y = gas_mu({g}, {T} K)", CP.PropsSI("V", "T", T, "P", p, cp_name), 0.03)
            # Nitrogen: Calc follows Lemmon and Jacobsen (2004); CoolProp's dilute term is 6 % above it at 1000 K.
            case(f"gas_k_{g}_{T}", f"y = gas_k({g}, {T} K)", CP.PropsSI("L", "T", T, "P", p, cp_name), 0.07 if g == "N2" else 0.03)
        except ValueError:
            pass
    case(f"gas_rho_{g}", f"y = gas_rho({g}, 300 K, 1 bar)", 1e5 / (CP.PropsSI("gas_constant", cp_name) / CP.PropsSI("molar_mass", cp_name) * 300), 2e-3)

# Moist air against CoolProp's humid air (ASHRAE RP-1485) at 101.325 kPa.
P = 101325.0
for i, (Tc, RH) in enumerate([(0, 0.5), (20, 0.5), (24, 0.3), (35, 0.9), (50, 0.2), (-10, 0.8), (80, 0.1)]):
    T = Tc + 273.15
    W = CP.HAPropsSI("W", "T", T, "P", P, "R", RH)
    # Real gas (CoolProp): the ideal-gas relations are within about 1 %.
    case(f"psy_w_{i}", f"y = psy_w({Tc} degC, {RH})", W, 1e-2)
    case(f"psy_h_{i}", f"y = psy_h({Tc} degC, {W})", CP.HAPropsSI("H", "T", T, "P", P, "W", W), 1e-2, 300)
    case(f"psy_dew_{i}", f"y = psy_dew({W})", CP.HAPropsSI("D", "T", T, "P", P, "W", W), 1e-3)
    case(f"psy_wb_{i}", f"y = psy_wb({Tc} degC, {W})", CP.HAPropsSI("B", "T", T, "P", P, "W", W), 1e-3)
    case(f"psy_v_{i}", f"y = psy_v({Tc} degC, {W})", CP.HAPropsSI("V", "T", T, "P", P, "W", W), 3e-3)
    # Ideal gas (ASHRAE Fundamentals 2017, ch. 1, eqs 20, 22, 26, 32, 33/35), exactly.
    pws = _Sublimation_Pressure(T) * 1e6 if Tc < 0 else IAPWS97(T=T, x=0).P * 1e6
    Wi = 0.621945 * RH * pws / (P - RH * pws)
    case(f"ash_w_{i}", f"y = psy_w({Tc} degC, {RH})", Wi, 1e-9)
    case(f"ash_rh_{i}", f"y = psy_rh({Tc} degC, {Wi})", RH, 1e-9)
    case(f"ash_h_{i}", f"y = psy_h({Tc} degC, {Wi})", (1.006 * Tc + Wi * (2501 + 1.86 * Tc)) * 1e3, 1e-9, 1e-6)
    case(f"ash_v_{i}", f"y = psy_v({Tc} degC, {Wi})", 287.042 * T * (1 + 1.607858 * Wi) / P, 1e-9)
    pw = Wi * P / (0.621945 + Wi)
    pws_of = lambda t: _Sublimation_Pressure(t) * 1e6 if t < 273.15 else IAPWS97(T=t, x=0).P * 1e6
    case(f"ash_dew_{i}", f"y = psy_dew({Wi})", brentq(lambda t: pws_of(t) - pw, 180, 400, xtol=1e-12), 1e-9)
    def wb_eq(tw):
        twc = tw - 273.15
        ws = 0.621945 * pws_of(tw) / (P - pws_of(tw))
        if twc >= 0: w = ((2501 - 2.326 * twc) * ws - 1.006 * (Tc - twc)) / (2501 + 1.86 * Tc - 4.186 * twc)
        else: w = ((2830 - 0.24 * twc) * ws - 1.006 * (Tc - twc)) / (2830 + 1.86 * Tc - 2.1 * twc)
        return w - Wi
    case(f"ash_wb_{i}", f"y = psy_wb({Tc} degC, {Wi})", brentq(wb_eq, 180, T + 1e-9, xtol=1e-12), 1e-8)

for i, Tc in enumerate([-40, -10, 0, 0.01, 20, 60, 100]):
    T = Tc + 273.15
    ref = _Sublimation_Pressure(T) * 1e6 if Tc < 0 else IAPWS97(T=T, x=0).P * 1e6
    case(f"psy_pws_{i}", f"y = psy_pws({Tc} degC)", ref, 1e-6)

# Darcy friction factor: Colebrook-White solved exactly.
for i, (Re, rr) in enumerate([(1e3, 0), (2300, 1e-3), (4000, 0), (1e4, 1e-4), (1e5, 1e-3), (1e6, 1e-5), (1e8, 0), (1e7, 0.05), (5e3, 0.3)]):
    if Re <= 2300:
        ref = 64 / Re
    else:
        g = lambda f: 1 / math.sqrt(f) + 2 * math.log10(rr / 3.7 + 2.51 / (Re * math.sqrt(f)))
        ref = brentq(g, 1e-4, 1.0, xtol=1e-16)
    case(f"fdarcy_{i}", f"y = fdarcy({Re}, {rr})", ref, 1e-10)

def run(cases):
    text = "".join(f"### {id}\n" + "\n".join(lines) + "\n" for id, lines, *_ in cases)
    out = subprocess.run([BIN], input=text, capture_output=True, text=True).stdout
    got = {l.split("\t")[0]: l.split("\t")[1:] for l in out.splitlines()}
    bad = 0
    for id, lines, ref, rt, at in cases:
        g = got.get(id)
        if g is None or g[0] != "OK":
            bad += 1; print(f"ERROR {id}: {lines[-1]} -> {g}"); continue
        v = float(g[1].split(",")[0])
        if ref is not None and not (abs(v - ref) <= rt * abs(ref) + at):
            bad += 1; print(f"OFF   {id}: {lines[-1]}\n      got {v!r} want {ref!r} rel {abs(v - ref) / max(abs(ref), 1e-300):.2e} (tol {rt:g})")
    print(f"{len(cases) - bad} of {len(cases)} within tolerance")

if __name__ == "__main__":
    run(cases)
