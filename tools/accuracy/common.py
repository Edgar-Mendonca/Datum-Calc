import subprocess
import numpy as np
BIN = str(__import__("pathlib").Path(__file__).resolve().parents[2] / "target/release/examples/acc")
cases = []
def case(id, lines, ref, rtol=1e-9, atol=0.0, sort=False):
    cases.append((id, lines if isinstance(lines, list) else [lines], ref, rtol, atol, sort))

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

