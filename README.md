<div align="center">

<img src="docs/brand/datum-calc-icon.svg" width="88" alt="Datum Calc">

# Datum Calc

**Engineering calculations with real units, as readable maths, with checks and a printable calc sheet.**

[![Latest release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Calc?label=release&color=A8650F)](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Edgar-Mendonca/Datum-Calc/ci.yml?label=CI&logo=githubactions&logoColor=white)](https://github.com/Edgar-Mendonca/Datum-Calc/actions/workflows/ci.yml)
[![Downloads](https://img.shields.io/github/downloads/Edgar-Mendonca/Datum-Calc/total?color=A8650F)](https://github.com/Edgar-Mendonca/Datum-Calc/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-A8650F)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4?logo=windows&logoColor=white)](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-engine-B7410E?logo=rust&logoColor=white)](crates/core)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![SolidJS](https://img.shields.io/badge/SolidJS-UI-2C4F7C?logo=solid&logoColor=white)](ui/src)

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-A8650F?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest)
[![What's new](https://img.shields.io/badge/What%27s_new-D98E1F?style=for-the-badge&logo=readthedocs&logoColor=white)](CHANGELOG.md)
[![Report an issue](https://img.shields.io/badge/Report_an_issue-C0392B?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Edgar-Mendonca/Datum-Calc/issues/new)
[![Memory and roadmap](https://img.shields.io/badge/Memory_%26_roadmap-0C1A2B?style=for-the-badge&logo=bookstack&logoColor=white)](docs/MEMORY.md)

</div>

<img src="docs/images/pack.png" alt="Datum Calc: a pump curve against the system curve, with the operating point solved and checked" width="100%">

## What it does

Datum Calc is a desktop app for engineering calculation sheets. You write the calculation top to bottom, as on paper: an equation per line with its units, text for headings and references, and checks against your limits. It prints as a clean calc sheet with a title block and page numbers, ready to hand in.

1. **Write the equations.** `Q = 120 m^3/h`, `H = 45 m`, `P = rho*g*Q*H/eta`. Greek letters and subscripts are typed simply (`sigma_allow`).
2. **Check the results.** Every answer carries its unit (a torque in N·m, an AC current as a complex phasor such as (12.04 − 3.346j) A or 12.5 A∠−15.53°, ω = 2πf in rad/s; any result in any unit of its kind), and `check sigma <= sigma_allow` shows PASS or FAIL with the utilisation ratio.
3. **Show the numbers.** View › Numbers repeats each equation with its values put in, as on a hand calculation.
4. **Print the calc sheet.** Fill in the title block (project, calc number, by, checked, date, revision) and save a PDF.

**Thirty-seven calc packs** start you off (File › New from pack), each with its inputs at the top, its results and checks below and its references at the end, and each checked against a hand calculation in the tests:

| Rotating equipment | Process | Mechanical | Electrical | Control | HVAC |
| --- | --- | --- | --- | --- | --- |
| Pump power, efficiency and motor size · NPSH available against required · Pump curve against system curve (operating point) · Compressor polytropic head and power · Shaft torsion · Flat belt drive | Pipe pressure drop (Darcy–Weisbach, Colebrook) · Heat exchanger duty and LMTD · Tank volume and fill time · Pipe wall thickness · Heat loss from an insulated pipe · Tank heating time · Parallel pipes: flow split · Pipe flow in any regime · Steam turbine: Rankine cycle · Pump curve from test data · Tank draining through an orifice · Orifice plate flow meter (ISO 5167-2) · Double-pipe heat exchanger (ε-NTU) | Thin-walled pressure vessel · Beams: deflection and bending stress · Bolt preload and tightening torque · Thermal expansion of a pipe · Column buckling (Euler) · Fillet weld in shear · Bolted flange · Helical compression spring · Shaft fatigue and bearing life | Electric motor: current, power factor and starting current · Cable voltage drop · AC circuit: impedance, current and power factor · RC low-pass filter: Bode plots · Three-phase load and power-factor correction · Motor current harmonics from a sampled waveform (spectrum, rms, THD, filter) · Short circuit at a switchboard (IEC 60909) | DC motor speed control with a PI controller (poles, overshoot, settling, phase margin) | Air-handling unit cooling coil (psychrometrics, coil load, duct) |

<table><tr>
<td width="50%"><img src="docs/images/print.png" alt="The printed calc sheet with its title block"><br><sub>The printed calc sheet: title block, maths, results, PASS/FAIL checks, page numbers.</sub></td>
<td width="50%"><img src="docs/images/units.png" alt="Equations with units and the Variables panel"><br><sub>Inputs with units and descriptions; every name, value and unit in the Variables panel.</sub></td>
</tr></table>

It is for mechanical, process, structural and electrical engineers, students and lecturers: everyone who writes calculations. It is part of the [Datum family](https://edgar-mendonca.github.io/Datum/) of free, open-source desktop tools for engineers and scientists; its page on the family site is [edgar-mendonca.github.io/Datum/apps/calc](https://edgar-mendonca.github.io/Datum/apps/calc).

## Where it is going

| Version | What |
| --- | --- |
| 0.1.0 – 0.3.3 ✅ | The calc sheet and its printing with a summary of checks; units, equations, checks, solve and plot; tables and pictures; thirty-nine calc packs, among them a compressor data sheet with performance maps; several equations solved together; vectors and matrices with units; small programs (if, for, while) in a region; water, steam (IAPWS-IF97) and gas properties; data from spreadsheets and CSV files, and curve fitting; differential equations with units; units of your own, templates and a company title block; export to a .docx document and to a web page; hide and fold regions; transfer functions with step responses, poles and stability margins; sampled signals with spectra, rms, THD and filters; pipe flow, pump specific speeds and orifice plates by ISO 5167-2; heat exchangers by LMTD and ε-NTU and convection correlations; cables, short-circuit currents by IEC 60909 and symmetrical components; stress, fatigue, buckling, thick cylinders, bearing life and gear teeth; moist air (psychrometrics) and ducts; integrals, derivatives and polynomial roots with units; the least or greatest value of an expression, with constraints; equations with their numbers; complex numbers for AC circuits, phasors and Bode plots; a Getting Started sheet; recovery per window; Save changes? before a sheet is replaced; hardening against freezes, a fast window on large sheets and error messages that say what to write; every release installed and used on a clean Windows machine before it is published; exact fractions with simplify, expand and factor; 250 materials from Datum Atlas as names with units; two-tone icons, a File page with every pack filtered by field, and a window that fits small screens; statistics, parameter studies, contour plots, sliders on inputs, tables read from and saved to spreadsheet files, locked regions, preferred units, and an integrity release (frequencies and angular speeds, failed lines, roots, one check summary everywhere) and a data-safety release (damaged files, safe saving, where tables came from, an accuracy gate), every pack's scope and limits, how each solve and optimisation ended, and gauge pressures and standard gas volumes kept apart from absolute pressures and actual volumes, a pressure-vessel pack in the corroded condition, and material values that say they are typical values, with checks that rest on them flagged |
| 0.3.4 – 0.3.6 → | Engine code split into smaller parts, with the same results |
| 0.4 | A command line to check and export sheets, a documented exchange format, review and sign-off, recalculating only what changed |
| 1.0 | A signed installer, a validation report of every pack, a user guide |
| 1.0 | A validation report, a user guide, a signed installer |

File › Roadmap in the app shows the full list; it comes from [`docs/site.json`](docs/site.json).

## Install

Download `DatumCalc-x.y.z-setup.exe` from the [latest release](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest) and run it. It installs for your user only, in seconds, and updates itself from File › Updates. Each release has a `SHA256SUMS.txt` to check the download. Datum Home (from the family site) can install and update it too.

Free and open source (MIT). Windows first. No accounts, no telemetry: your files stay on your computer, and the only network call is the update check.

## Build from source

```bash
npm ci
npm run build:ui
cargo test --workspace
npx tauri build --bundles nsis
```


## Part of the Datum family

Free, open-source desktop tools for engineers, scientists, researchers and analysts: [edgar-mendonca.github.io/Datum](https://edgar-mendonca.github.io/Datum). MIT licence; see [NOTICE](NOTICE) for third-party code and data.


## The apps

| | App | What it is for | Latest | |
| :---: | --- | --- | --- | --- |
| <img src="https://raw.githubusercontent.com/Edgar-Mendonca/Datum/HEAD/brand/datum-plan-icon.svg" width="56" alt=""> | **[Datum Plan](https://edgar-mendonca.github.io/Datum/apps/plan)** | Plan, schedule, track and report projects. For project managers, planners, engineers and contractors. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Plan?label=&color=0B5CAD)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Plan) |
| <img src="https://raw.githubusercontent.com/Edgar-Mendonca/Datum/HEAD/brand/datum-plot-icon.svg" width="56" alt=""> | **[Datum Plot](https://edgar-mendonca.github.io/Datum/apps/plot)** | Analyse data and make publication-ready graphs. For scientists, researchers, lab teams and students. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Plot?label=&color=0E8C7F)](https://github.com/Edgar-Mendonca/Datum-Plot/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Plot/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Plot) |
| <img src="https://raw.githubusercontent.com/Edgar-Mendonca/Datum/HEAD/brand/datum-atlas-icon.svg" width="56" alt=""> | **[Datum Atlas](https://edgar-mendonca.github.io/Datum/apps/atlas)** | Choose materials with property charts and selection indices. For design and materials engineers, and students. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Atlas?label=&color=6C4AB6)](https://github.com/Edgar-Mendonca/Datum-Atlas/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Atlas/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Atlas) |
| <img src="https://raw.githubusercontent.com/Edgar-Mendonca/Datum/HEAD/brand/datum-sim-icon.svg" width="56" alt=""> | **[Datum Sim](https://edgar-mendonca.github.io/Datum/apps/sim)** | Model and simulate dynamic systems: block diagrams, control and motors. For control, mechanical, electrical, process and mechatronics engineers. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Sim?label=&color=C2410C)](https://github.com/Edgar-Mendonca/Datum-Sim/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Sim/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Sim) |
| <img src="https://raw.githubusercontent.com/Edgar-Mendonca/Datum/HEAD/brand/datum-calc-icon.svg" width="56" alt=""> | **[Datum Calc](https://edgar-mendonca.github.io/Datum/apps/calc)** | Engineering calculations with real units, readable maths, checks and a printable calc sheet. For every engineer who writes calculations. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Calc?label=&color=A8650F)](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Calc) |
| <img src="https://raw.githubusercontent.com/Edgar-Mendonca/Datum/HEAD/brand/datum-mesh-icon.svg" width="56" alt=""> | **[Datum Mesh](https://edgar-mendonca.github.io/Datum/apps/mesh)** | Finite-element analysis: stresses, deflections and temperatures in parts and frames, with a verification report. For mechanical, structural and process engineers. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Mesh?label=&color=B83250)](https://github.com/Edgar-Mendonca/Datum-Mesh/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Mesh/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Mesh) |
| <img src="https://raw.githubusercontent.com/Edgar-Mendonca/Datum/HEAD/brand/datum-pipe-icon.svg" width="56" alt=""> | **[Datum Pipe](https://edgar-mendonca.github.io/Datum/apps/pipe)** | Pipe stress analysis: displacements, support and nozzle loads, code stresses and an automatic isometric. For piping, stress and plant engineers. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Pipe?label=&color=4D7C0F)](https://github.com/Edgar-Mendonca/Datum-Pipe/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Pipe/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Pipe) |

See [CONTRIBUTING.md](CONTRIBUTING.md) for the checks, and [docs/MEMORY.md](docs/MEMORY.md) for the architecture and decisions.

Product and file-format names are trademarks of their owners and are used only to describe file compatibility.
