"""Shared by the accuracy batches: cases, the run against Calc's `acc` example, and the gate (0.2.34).

A batch fails (exit status 1) on any case outside its tolerance, an error, a wrong shape, a missing case or a crash,
unless the case is a known difference listed in KNOWN with its reason. A known difference that comes within tolerance
fails too, so the list is kept true. Each run writes a results file (results/<batch>.json) with every case's status.
"""
import json, pathlib, subprocess, sys
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[2]
BIN = str(ROOT / "target/release/examples/acc")
cases = []
def case(id, lines, ref, rtol=1e-9, atol=0.0, sort=False):
    cases.append((id, lines if isinstance(lines, list) else [lines], ref, rtol, atol, sort))

# Differences between models, not mistakes: each was looked into and is documented in README.md.
KNOWN = {
    **{f"water_{p}_{i}": "transport properties are given up to 900 °C (IAPWS 2008/2011 range); Calc refuses beyond" for p in ("mu", "k") for i in (11, 12, 13)},
    "water_h_px_6": "near the critical point Calc's IF97 two-phase state sits nearer IAPWS-95 than the iapws IF97 route",
    "water_x_6": "near the critical point, as water_h_px_6",
    "water_h_px_7": "near the critical point, as water_h_px_6",
    "water_x_7": "near the critical point, as water_h_px_6",
    "water_psat_5": "IF97 saturation near the critical point against the reference's IAPWS-95 route",
    "gas_cp_CH4_1000": "methane cp at 1000 K: NASA polynomials (Calc) against the reference's equation of state, about 1 %",
    "gas_mu_CH4_1000": "methane transport properties are given from 200 K to 625 K; Calc refuses beyond",
    "gas_k_CH4_1000": "methane transport properties are given from 200 K to 625 K; Calc refuses beyond",
}

def run(cases, batch):
    text = "".join(f"### {c[0]}\n" + "\n".join(c[1]) + "\n" for c in cases)
    p = subprocess.run([BIN], input=text, capture_output=True, text=True)
    if p.returncode != 0:
        print(f"CRASH: the acc example ended with status {p.returncode}\n{p.stderr[-2000:]}"); sys.exit(1)
    got = {l.split("\t")[0]: l.split("\t")[1:] for l in p.stdout.splitlines()}
    bad, known, results = 0, 0, []
    for c in cases:
        id, lines, ref, rt, at = c[:5]
        srt = c[5] if len(c) > 5 else False
        g = got.get(id)
        status, detail = "ok", ""
        if g is None:
            status, detail = "missing", "no result"
        elif g[0] != "OK":
            status, detail = "error", " ".join(g)
        elif ref is not None:
            re_ = [float(v) for v in g[1].split(",") if v]
            im_ = [float(v) for v in g[2].split(",") if v] if len(g) > 2 and g[2] else [0.0] * len(re_)
            v = np.array(re_) + 1j * np.array(im_)
            r = np.atleast_1d(np.array(ref, dtype=complex))
            if srt: v = np.array(sorted(v, key=lambda z: (round(z.real, 6), z.imag)))
            if v.shape != r.shape:
                status, detail = "shape", f"got {len(v)} values, want {len(r)}"
            else:
                err = np.abs(v - r); lim = rt * np.abs(r) + at
                if not np.all(np.isfinite(v)) or not np.all(err <= lim):
                    k = int(np.argmax(np.where(np.isfinite(err), err - lim, np.inf)))
                    status, detail = "off", f"entry {k}: got {v[k]} want {r[k]} rel {err[k] / max(abs(r[k]), 1e-300):.2e} (tol {rt:g})"
        why = KNOWN.get(id)
        if status != "ok" and why:
            known += 1; print(f"KNOWN {id}: {why}")
            status = "known"
        elif status == "ok" and why:
            bad += 1; status = "stale"; print(f"STALE {id}: listed as a known difference but now within tolerance; take it off KNOWN")
        elif status != "ok":
            bad += 1; print(f"{status.upper():6}{id}: {lines[-1][:90]} {detail}")
        results.append({"id": id, "status": status, "detail": detail, "known": why or "", "rtol": rt, "atol": at})
    out = ROOT / "tools/accuracy/results"
    out.mkdir(exist_ok=True)
    (out / f"{batch}.json").write_text(json.dumps({"batch": batch, "cases": len(cases), "failed": bad, "known": known, "results": results}, indent=1))
    print(f"{batch}: {len(cases) - bad - known} of {len(cases)} within tolerance, {known} known differences, {bad} failing")
    sys.exit(1 if bad else 0)
