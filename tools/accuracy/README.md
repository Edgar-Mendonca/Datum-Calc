# Accuracy checks

Calc's results against independent references: mpmath, iapws (IAPWS-IF97 and IAPWS-95), CoolProp, scipy and numpy,
and formulas written again from their sources (Incropera, ISO 5167-2, IEC 60909, IEC 60028, Shigley).

```bash
python -m venv .venv && .venv/bin/pip install -r tools/accuracy/requirements.txt
cargo build --release -p datum-core --example acc
cd tools/accuracy && for f in acc1 acc2 acc3 acc4; do ../../.venv/bin/python $f.py; done
```

Each script prints the cases outside their tolerance and a count, writes every case's status to
`results/<batch>.json`, and ends with status 1 when a case fails (0.2.34: CI runs them on every push and fails the
build). A difference between models that was looked into is listed in `KNOWN` in `common.py` with its reason; it is
reported but does not fail, and it fails once it comes within tolerance, so the list stays true. Known differences (0.2.21): water transport
properties stop at 900 °C (IAPWS 2008/2011 range); near the critical point (22 MPa) Calc's IF97 two-phase states
sit nearer IAPWS-95 than the iapws IF97 route; methane cp at 1000 K differs by up to 2.5 % between NASA (Calc),
CoolProp and JANAF; nitrogen conductivity follows Lemmon and Jacobsen (2004), which CoolProp's dilute term exceeds by 6 % at 1000 K (and air's with it); moist air follows ASHRAE's ideal-gas relations, about 0.5 % below the real-gas model.
