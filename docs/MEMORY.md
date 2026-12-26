# Datum Calc: project memory

> **Read this at the start of each session** (`CLAUDE.md` says so). It records what exists, why, and what comes next. Update it at the end of every session.

| | |
| --- | --- |
| **Product** | Datum Calc: engineering calculation sheets with real units, readable maths, checks (PASS/FAIL with utilisation) and a printable calc sheet with a title block |
| **Current version** | **0.1.6** (released 2026-10-28). Earlier: 0.1.0, 0.1.1, 0.1.2, 0.1.3 (the convention build), 0.1.4, 0.1.5 |
| **Repo** | `Edgar-Mendonca/Datum-Calc` · working branch `claude/festive-fermi-ir7jyi` (the first branch pushed, so also the default branch) |
| **Stack** | Rust (engine `crates/core` + shell `src-tauri`), Tauri 2, WebView2, SolidJS + Vite UI in strict TypeScript (TSX), plain CSS with light/dark tokens, IBM Plex fonts; KaTeX for maths from 0.1.1; Chart.js for plots from 0.1.2. No Python |
| **Code size** | About 4,000 lines at 0.1.1: core 2,000 (with 600 lines of tests), shell 350, UI 1,600 TSX + CSS |
| **Installer** | NSIS `.exe`, per-user install: `DatumCalc-x.y.z-setup.exe` + `SHA256SUMS.txt` |
| **Brief** | [Datum/briefs/DATUM-CALC.md](https://github.com/Edgar-Mendonca/Datum/blob/HEAD/briefs/DATUM-CALC.md) (hub session 13); plan in [PLAN-0.1.md](PLAN-0.1.md) |
| **Reference repos** | `Edgar-Mendonca/Datum-Plan` (the reference implementation: ribbon, backstage, options, print, updater, help, roadmap, workflows, UI and hardening tests) · `Edgar-Mendonca/Datum` (the hub: FAMILY.md, MEMORY.md, brand, site) |

---

## 1. Architecture

```mermaid
flowchart LR
  subgraph UI["Window (WebView2) · ui/src/*.tsx → Vite → ui/dist"]
    Store[store.ts: signals for the sheet, selection,<br/>editing, zoom; act(op)]
    Rib[ribbon.tsx: tabs, symbol keys, Tell Me]
    Sheet[sheet.tsx: the page, title block, regions]
    Print[print.tsx: measured pages, title block, Page x of y]
  end
  subgraph Shell["src-tauri (Rust)"]
    Main[main.rs: commands, files, options,<br/>recovery, recent]
    Upd[update.rs: GitHub releases,<br/>SHA-256, silent install]
  end
  subgraph Core["crates/core (pure Rust, tested)"]
    Doc[sheet.rs: Sheet, Region, Op,<br/>Doc with undo/redo, .dcalc]
    Eng[units.rs → parse.rs → eval.rs<br/>latex.rs, solve.rs]
  end
  UI -- invoke --> Shell --> Core
```

### Files

```
crates/core/src/lib.rs         the engine's modules
crates/core/src/sheet.rs       Sheet (title block, page, units, digits, regions), Region (id, kind, text, unit, style, data), Op (Insert, Set, Delete, Move, Title, SheetSet, Ui, Batch), Doc (apply on a copy, undo/redo, open/save), tolerant .dcalc reader
crates/core/src/units.rs       dimensions (7 SI exponents + an angle tag), ~200 units with NIST factors, absolute temperatures (°C, °F with offsets), unit expressions, the display ladders (SI and US), labels (m³/h, W/(m²·K))
crates/core/src/parse.rs       lexer and Pratt parser: assignments, user functions, ranges, check, solve … for x in a .. b, plot … for x in a .. b; units after numbers and after brackets; 4j imaginary numbers; character spans for errors
crates/core/src/eval.rs        values (SI + dimension + abs temperature + vector + imaginary parts + the N·m reading), operators and complex arithmetic with dimension rules, built-in functions and constants, the sheet top to bottom (RegionOut: LaTeX, result, unit choices, check, plot, error), Variables, number formatting
crates/core/src/materials.rs   the materials library (data/materials.json, from Datum Atlas by tools/materials.py), KEYS: Atlas property → sheet name and unit
crates/core/src/sym.rs         exact algebra: rationals (i128), polynomials and fractions of them, reduce (GCD for one symbol), factor (rational roots), from the sheet's expressions, text and LaTeX
crates/core/src/latex.rs       expression tree → LaTeX (fractions, roots, subscripts, Greek, units in roman)
crates/core/src/solve.rs       Brent's method after a 200-step scan for a sign change
crates/core/src/numeric.rs     spline, pchip, interp2 and eig/eigvecs (Jacobi for symmetric, Hessenberg + QR otherwise), with units
crates/core/src/stats.rs       median, var, quantile, corr, normal and t distributions, gamma, fact, comb
crates/core/src/packs.rs       the twenty-five calc packs (include_str! of crates/core/packs/*.dcalc), cards for File › New
crates/core/packs/getting-started.dcalc  the Getting Started sheet (packs::GETTING_STARTED, opened from File › Home and Help)
crates/core/examples/dump.rs   also `-- <pack id> [us] [numbers]` dumps a pack as the window's state (used to render every pack in the built window for a check by eye)
crates/core/examples/packs.rs  prints every pack worked out in SI and US units, for checking by eye
crates/core/examples/bench.rs  speed probe: each pack's time; `-- big` dumps every pack in one sheet as the window's state (for timing the window)
crates/core/examples/errs.rs   error-message probe: runs `tools/errors/cases.txt` (wrong lines of every kind) and prints each message with the part of the line it marks
crates/core/packs/*.dcalc      the packs themselves (open and edit them in the app; `ui.pack` holds id, field, description)
crates/core/src/tests.rs       every unit factor vs NIST, temperatures, dimension errors, display, formatting, parser, functions, vectors, checks, solve (Colebrook), plot, LaTeX, a whole pump sheet; `tests::packs`: every pack against its hand calculation
crates/core/tests/public_words.rs FAMILY §13: no commercial product name in any file (names kept as hashes)
crates/core/src/hardening.rs   FAMILY §11: failed edits change nothing, random edits keep invariants and undo restores, damaged files, speed gate
crates/core/examples/dump.rs   the UI test fixture (a small pump sheet as `state` returns it)
src-tauri/src/main.rs          commands: state, apply, history, new_sheet, open, save, save_file, pick_image, options, set_options, autosave, recovery, recover, recent, startup_file, version, open_url, quit, check_update, install_update
src-tauri/src/update.rs        the family updater (REPO = Edgar-Mendonca/Datum-Calc)
ui/index.html                  the icon sprite (amber)
ui/src/main.tsx                layout, left bar (Steps, Variables, Checks, Symbols, Functions, Units; Setup, Print), status bar, keys, startup, recovery, F6 between areas, the live region
ui/src/store.ts                signals and act()/call()
ui/src/api.ts                  Tauri bridge and types
ui/src/ribbon.tsx              title bar, ribbon (Home · Insert · Math · Units · Check · View · Help, Format contextual), Tell Me
ui/src/backstage.tsx           File page: Home, Export, Options, Print, Roadmap, Updates
ui/src/sheet.tsx               the page canvas: title block, regions, the region editor, the table editor (local until Done/Esc/click outside), picture choice
ui/src/calc.tsx                KaTeX (cached), MathView (maths, result, unit menu, PASS/FAIL, error with the marked span, warning), PlotView (Chart.js, family style), TableView, ImageView
ui/src/panes.tsx               the left pane: Steps, Variables, Checks, Symbols, Functions, Units (search, drag grip), template() for a function's arguments
ui/src/print.tsx               File › Print: pages packed from measured regions, title block on every page, references at the end
ui/src/dialogs.tsx             title block, getting started, glossary, shortcuts, save before closing
ui/src/help.tsx                the ? cards (HELP table)
ui/src/roadmap.tsx             File › Roadmap from docs/site.json
ui/src/cmds.ts                 commands for the ribbon, keys and Tell Me
tests_ui/run.cjs               Playwright UI tests against ui/dist with a mocked bridge; an axe-core accessibility run (section 17)
.github/workflows/ci.yml       clippy, tests, UI checks and tests, cargo deny, Windows (macOS dropped in 0.2.28)
.github/workflows/release.yml  Windows installer + SHA256SUMS.txt, release notes from CHANGELOG
```

### Release flow

1. Bump `src-tauri/Cargo.toml` and `crates/core/Cargo.toml`; CHANGELOG section `## X.Y.Z — date`; update this file and `docs/site.json`.
2. Commit and push to the working branch.
3. Run `release.yml` (workflow_dispatch; it creates the tag `vX.Y.Z` and the GitHub Release with the installer and `SHA256SUMS.txt`).
4. Users get it from File › Updates; Datum Home installs it from the same release.

### How we work (the workflow, from Datum Plan)
1. **The user reviews the last release** and sends screenshots with bugs and wishes.
2. **Diagnose first.** Reproduce in the test harness or the real app before changing code.
3. **Bigger asks get a plan file** (`docs/PLAN-x.y.md`). For 0.1 the brief already answered every question, so the plan was written and building started at once.
4. **Engine first** (`crates/core`, with a unit test), then the UI.
5. **Check in the real app** under Xvfb (build `target/debug/datum-calc`, start it on `:99`, drive it with xdotool, screenshot with `import -window root`).
6. **Add a UI test** for every bug and feature (`tests_ui/run.cjs`).
7. **Run the checks:** clippy `-D warnings`, `cargo test --workspace`, `npm run check:ui`, the UI tests, `cargo deny check`.
8. **Release** (above), then watch CI and the release run.
9. **Report to the user** in plain language: what changed, what was checked, what is not done.

---

## 2. Decisions

| Version | Decision | Why |
| --- | --- | --- |
| 0.1.0 | Every product decision comes from the hub brief (session 13): name, amber accent, `.dcalc`, identifier, stack, KaTeX, ribbon tabs, logo, the week plan and the cut order | Decided with the user for the convention; no questions before building |
| 0.1.0 | The shell, ribbon, backstage, options, help, roadmap, updater, workflows and tests are copied from Datum Plan and renamed | FAMILY §12: copy, don't reinvent |
| 0.1.0 | Regions are a flat list in reading order (no free x/y placement) | A calc is read top to bottom; order is the evaluation order; simpler editing, printing and tests |
| 0.1.0 | Each region keeps the text the user typed; results, LaTeX and errors are computed from it, never stored | What is printed is always what the engine computes from the text |
| 0.1.0 | Calc's parser is its own small Pratt parser, not Plan's GridCraft formula engine | GridCraft evaluates spreadsheet formulas without units; Calc needs units on numbers, assignments, ranges and user functions. Plan's lesson kept: the engine computes, errors stay on their own line |
| 0.1.0 | The `.dcalc` reader opens damaged files field by field and drops only the regions it cannot read; ids are renumbered when duplicated | FAMILY §11 hardening: damaged files open as far as possible |
| 0.1.0 | Printing packs regions measured at the printed width into pages, never cutting a region; references (style Reference) print at the end | A calc sheet must look professional; equations split over pages are hard to check |
| 0.1.0 | The region editor stays open when the ribbon is clicked (Math and Units keys type into it) | The symbol keys would otherwise end the edit before typing |
| 0.1.0 | Page text stays dark on a light page in the dark theme | The page is paper; it prints black on white |
| 0.1.1 | Angle is a soft tag: it never makes values incompatible, but picks rad/s, rpm or degrees for display | An angle is a ratio; rpm ↔ rad/s works with rad = 1, and sin(30 deg) needs no special case |
| 0.1.1 | °C and °F values are absolute temperatures (`abs`); a difference of two is plain kelvin; adding a difference keeps it absolute; a mean stays absolute; a difference asked in °C shows as Δ°C | Engineers mix both; the classic mistake (°C × factor with the offset) must not happen |
| 0.1.1 | After a number, the first word is a unit if it is one; after that `*` and `/` continue the unit only for units that are not names on the sheet; `2*t` is never a unit | Readable input (`120 m^3/h`) without surprises when a name is also a unit symbol |
| 0.1.1 | σ is not a built-in constant (it is the usual name for stress); Stefan–Boltzmann is `σ_SB`. Constants (g, π, e, R, σ_SB, N_A, k_B, c_0) give way to names on the sheet | The brief lists σ; a silent constant behind an undefined stress would be dangerous |
| 0.1.1 | Utilisation is demand over capacity: lhs/rhs for ≤ and <, rhs/lhs for ≥ and > | A check reads the same whichever way it is written |
| 0.1.1 | Solve and plot exist already in 0.1.1 (the engine had them); 0.1.2 brings tables, pictures and the units list | Engine first; the cut order (image, table, plot) still holds |
| 0.1.1 | The window shows results only from the engine (`calc` in every `Out`); the whole sheet is worked out after every change | Simple and fast enough (1,500 lines well under a second in release builds; a speed gate tests it) |
| 0.1.1 | KaTeX and Plex fonts are bundled as woff2 only (a Vite transform drops woff/ttf) | Smaller installer; WebView2 reads woff2 |
| 0.1.2 | A table is columns (name, unit, optional formula) over rows of typed cells; each column becomes a vector; formula columns are evaluated with the columns to their left | Pump curves and data-sheet values are tables; vectors plug into interp, sum, max and plots |
| 0.1.2 | The table editor keeps its edits local and saves them as one change when it closes | Every save re-renders the sheet; typing from cell to cell must not lose focus, and undo should undo the whole edit |
| 0.1.2 | After a unit, `*` and `/` never read the constants (g, e, R, c_0), a function's parameters or a `for` variable as units | 0.1.1 read `kg/m^3*g` as grams (found when checking the table formula in the real app) |
| 0.1.3 | Packs are plain .dcalc files embedded with include_str!, each with a test comparing its results with hand values worked out independently (in the test comments) before running | The brief: every pack is a test; the files stay editable in the app |
| 0.1.3 | Text after `#` on a line is its description (shown beside it, printed) | A calc sheet describes its inputs; packs needed it |
| 0.1.3 | Pack units are set per region where the automatic choice would mislead (kN·m for moments, N·m for torque, kVA/kvar) | Energy and torque share a dimension; apparent power shares watts |
| 0.1.3 | Pack references cite textbooks and standards (White, Karassik, Colebrook, Brown, Incropera, Roark, Gere, Shigley, Chapman; IAPWS-IF97, ASME VIII-1 UG-27, ISO 898-1/724, IEC 60034-1) | The brief: each pack cites its textbook or open standard |
| 0.1.4 | An input literal shows in its typed unit when that unit belongs to the sheet's system (or to both); otherwise the ladder converts it | 8356 cm⁴ must not read 83.56×10⁶ mm⁴; a US sheet should still show US units |
| 0.1.4 | Numbers ≥ 10⁴ are rounded to the significant figures and grouped with thin spaces | 274863 showed six figures with digits = 4 |
| 0.1.4 | Getting Started is a sheet (like a pack), not only a dialog | People learn by changing a working example |
| 0.1.6 | `Doc::save` writes `name.dcalc.saving` and renames it over the sheet; `Doc::open` refuses files over 64 MB and reads bytes lossily; `normalize` cuts regions (5,000), text (20,000), pictures (8 MB), table rows (2,000) and columns (50); edits beyond them fail | A crash mid-save must never damage a sheet; a hostile file must not exhaust memory |
| 0.1.6 | ErrorBoundary around each region, the sheet view, the Variables panel and each printed region; utilisation formatted by `ratio()` that accepts anything | A UI test with malformed engine output showed the panel's `toFixed` could blank the whole window |
| 0.1.6 | A check's left side reads in the unit its name is shown in (`Env::shown`) | 0.0095 ≤ 0.03 for a percentage check |
| 0.1.6 | An input keeps its typed unit when the other system has no ladder for it; electrical units and cP/cSt are neutral; US head is BTU/lb | ohm/km became SI base units on a US sheet; cP became Pa·s |
| 0.1.6 | The print summary of checks is a pseudo-region (id −1) measured and packed like the others, saved in `sheet.ui.print.summary` | Reuses the page packing; a long summary moves the sheet down instead of overlapping |
| 0.1.5 | Lines are limited to 60 nested levels and 1,000 symbols, trees deeper than 400 are refused, and the sheet is worked out on its own 64 MB-stack thread | Thousands of brackets overflowed the stack (an abort on any build); the release build aborts on any panic, so limits come first and the thread is a second guard |
| 0.1.5 | Results must be finite and unit powers within ±60; unit powers in a unit expression above 60 are not read as units | 1e308×10 showed nothing; m^999 was silently m^127; i8 saturation made −128 whose abs() panicked (found by the new fuzz test) |
| 0.1.5 | The angle tag is dropped by roots and fractional powers when it does not divide evenly | ∛ of a torque from P/n (rad⁻¹) failed in the shaft pack |
| 0.1.5 | Substituted values use the unit each name is shown in on its own line (`Env::shown`) | Base units (m²·kg/s²) for a torque read badly next to its N·m line |
| 0.1.5 | The fuzz test builds random sheets from the grammar (numbers with units, names, operators, functions, checks, solve, plot, ranges, tables), 600 sheets per run in CI; 6,000 × 3 seeds and a release run before this release | Random characters rarely reach the evaluator; grammar-shaped input found two real panics at once |
| 0.1.1 | `release.yml` ran once on a push trigger to register it (tag pushes are blocked from the session); later releases use workflow_dispatch | A workflow needs one run before GitHub lists it |
| 0.1.7 | Windows publisher "Datum"; copyright stays "© 2026 Edgar Mendonca" | Family-wide rule (FAMILY §9) |
| 0.1.8 | Complex values are `Val.im` beside `Val.v` (empty when real) and become real again when the imaginary part is round-off (j² = −1) | One value type keeps vectors, units and errors working for both; tests compare strings like "-1" |
| 0.1.8 | `4j`/`4i` (letter touching the number) is always imaginary; `j`/`i` alone are constants a name on the sheet replaces; results always use j | Same as the built-in constants (g, e); j is the electrical habit |
| 0.1.8 | A unit after brackets applies to the bracket: `(3 + 4j) Ω` (`E::Unit`), not when the word is one of the sheet's names | `3 + 4j Ω` adds a number to ohms, an error that would surprise every electrical user |
| 0.1.8 | Polar form is a sheet setting (View › Polar, `Sheet.polar`), not per result | One reading per sheet, like Numbers and Figures |
| 0.1.8 | `Val.nm`: a force (or load per length) times a length, a plain factor of it or a sum with it shows in N·m; energy with an angle tag (P/ω) uses the torque ladder | Issue 2: torque came out in J; no pack changed, as packs pinned their units |
| 0.1.9 | Recovery copies are per window: `recovery/<pid>-<time>.dcalc/.json`, with `<id>.lock` held (`File::try_lock`) while the window runs; a copy whose lock is free is offered, newest first; 0.1.8's `recovery.dcalc` too | Two windows shared one copy and deleted each other's; the OS frees the lock when a window crashes, so no process list is needed |
| 0.1.9 | Dialog `no` runs only on the cancel button; × and Esc just close | Discard must delete the copy, × means "not now" |
| 0.1.9 | No utilisation for checks on absolute temperatures | A ratio of kelvins (0.91 for 30 °C ≤ 60 °C) reads as a margin it is not |
| 0.1.9 | rad/s not added to the menu of Hz results | 50 Hz would read as 50 rad/s; the Hz/rpm mix-up is already a known limit, not to be widened |
| 0.1.10 | `keep(then)` in cmds.ts guards every way a sheet is replaced (New, Open, pack, recent, update); `then(true)` after Don't save | Only window close asked; a new route must go through `C.open/newSheet/pack` or `keep` |
| 0.1.10 | `recovery` returns the copy's id; `recover(keep, id)` acts on that copy only | Two windows starting together saw the same newest copy; Discard in the second removed one never shown |
| 0.1.10 | Lock files younger than a minute are never cleaned; `take_lock` retries with a new id and removes a lock it could not take | A window between creating and locking its lock looked abandoned |
| 0.1.10 | Updates need SHA256SUMS.txt; the shell writes a recovery copy, then exits (unless the user chose Don't save) | Installing exits at once; unsaved edits since the last autosave were lost |
| 0.1.10 | A unit after brackets only on a plain or complex value; `nm` set for typed units with `*` (N*m), cleared by an angle factor | Review found (F/A) MPa multiplying instead of erroring, and M2*2 shown in J |
| 0.1.10 | An independent review (a fresh agent, read-only, given the diff, not my conclusions) before a release that changes the engine or the shell | It found two recovery data-loss paths and two misleading units that my own checks missed |
| 0.1.11 | ω = 2πf is marked `Val.w` (from `Val.pi`, a plain number made with π), shown in rad/s, without changing its dimension | A first try put the angle tag on ω: then ωτ, ωL/R and 1/(1 + jωτ) showed in degrees (×180/π) |
| 0.1.11 | A frequency shown in a unit with the other angle tag converts cycles ↔ radians (×2π): 50 Hz = 3000 rpm, 314.2 rad/s = 50 Hz | Hz counts cycles, rad/s and rpm (as defined, 2π/60 rad/s) radians; SI makes both 1/s, which read 50 Hz as 477.5 rpm |
| 0.1.11 | `units::label`: a kind with no ladder is written with one named unit and up to three base units, fewest parts and smallest powers first; usual units (W/m², kg/(m²·s), kg·m²) are ladder entries | User report: torque offered m²·kg/s; base units read badly for any compound kind |
| 0.1.11 | `Val.pi` is the power of π (2π: +1, 1/(2π): −1); only a positive power marks ω, a negative one undoes it; a bare number after ∠ is degrees; ∠ binds (6, 7) | Review: 1/(2π)·√(k/m) showed in rad/s; 230∠-30 read −30 rad; 10^2∠30 bound inside the power |
| 0.1.11 | Unit menu › Other unit… takes any unit of the kind; `∠` and `/_` for phasors; `log` after a plot range; `par`, `db`, complex trig; complex tables | The two user reports asked for a full solution, not the two cases |
| 0.1.12 | The window is made in `setup` from tauri.conf.json (`"create": false`) and opens WebView2's debugging port only when `DATUM_CALC_TEST_PORT` is set | Tauri always passes its own WebView2 arguments, so WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS is ignored; the test must drive the exact published installer |
| 0.1.12 | The release workflow runs tests_win/smoke.ps1 on the built installer before publishing | The user cannot test on Windows; nothing ships that a clean machine cannot install, update, use, recover and uninstall |
| 0.2.0 | Fractions are recognised when shown (continued fractions, denominator ≤ 10 000, within 4 ulp), not carried through the engine | Exact arithmetic everywhere would mean rewriting every operation with units; the recognition is reliable for the arithmetic of small fractions and leaves π, √2 as decimals |
| 0.2.0 | Exact algebra is its own module on polynomials with rational coefficients; only + − × ÷ and whole powers; undefined names are symbols | A small, testable core that never gives an inexact "exact" answer; anything else is refused with a plain message |
| 0.2.0 | `y = expand(…)` keeps the expression in `Env.exprs`; using y as a value says it is an expression; any later definition of y as a value drops it | Expressions are reused by later algebra lines without a general symbolic engine |
| 0.2.0 | Powers above 1000 are refused (MAX_DEGREE); text brackets a sum or product after /, a fraction before a symbol or a unit | Review: nested powers aborted the app (memory); x + 1/x − 1 read as something else |
| 0.2.1 | A material is a region (Kind::Material), not syntax: its properties become names `<prop>_<name>` (ρ_steel) | The grammar has no strings or member access; a region gives a picker, a datasheet on the sheet and in print, and names in the Variables panel |
| 0.2.1 | The picked material's values are kept in the region's data (`mat`, `sources`); the library only fills a region written by hand | An issued calculation must read the same after the library is updated |
| 0.2.1 | Fracture toughness (MPa·√m) and prices and eco data are left out | Half powers are not dimensions Calc has; prices and eco data are not for calc sheets |
| 0.2.1 | A material's suggested name is unique on the sheet (steel, steel2); a material whose names are already defined above warns | Many materials share a word (32 are "steel"); a silent replacement changes results |
| 0.2.1 | The library is generated by tools/materials.py from an Atlas checkout and committed (data/materials.json, 116 KB, the Atlas commit inside) | Reproducible, no build-time dependency on the Atlas repository |
| 0.2.2 | Substituted angles are put in as radians | e^(0.3·162.7°) reads as e^48.8; radians are right everywhere, also inside sin() |
| 0.2.3 | Roadmap from 0.2.3 on (agreed with the user, 18 Nov): close the gaps a calc-sheet tool is expected to cover (systems, matrices, programs, thermophysical data, data in and fitting, ODEs, custom units and templates, export), then engineering modules. The browser version and the school-maths ideas are dropped for now. Comparisons with other products are made only in conversation, never in any file (FAMILY §13) | The user compared Calc with other calc-sheet tools and chose to make it stronger rather than broader |
| 0.2.3 | `solve eq1, eq2 … for x = guess, y = guess`: damped Newton with a forward-difference Jacobian (step √ε of the value), each unknown solved for relative to its size and each equation measured against the size of its terms (larger side, or the sum of |∂/∂ ln x| over the unknowns) at every step, after the 0.2.3 review found GPa beside a strain rejected; a singular Jacobian at the guess means the equations do not fix the unknowns, later it means no solution from there | Works with units (each unknown takes its guess's unit) and needs no ranges; the bracketed one-equation form stays |
| 0.2.19 | Optimisation (`optim.rs`, pure numbers; the statement in parse/eval like solve): over a range, 200 points then Brent near the best (global at that resolution); from guesses, an augmented Lagrangian (PHR) with BFGS on central differences (step 1e-7 of the scaled variable): variables over their guesses (a zero guess over its typed unit; up to two more passes rescaled by the answer when it lands far from the scale), the objective over its size at the guess, each constraint over the larger of its sides and its change for a move of the variables by their scales; a subproblem without a least value (x·y grows faster than the penalty) raises μ from the last good point rather than giving up; it stops when |max(c, −λ/μ)| ≤ 1e-9 (feasible, and no multiplier on a slack inequality), then least-change Newton steps put the active constraints at zero to round-off; an inequality is kept 1e-9 of its sides plus 1e-13 of its size inside (the check's tolerance is 1e-12); a variable within 1e-6 of its first scale of zero is snapped to 0 when that stays feasible (strict where the constraint is) and no worse to 1e-14; over a range, a value far below the scan between two points is a pole; 100 000 evaluations at most, integrals inside sharing calculus' budget (`calculus::shared`) | A local optimiser that needs no derivatives from the user and keeps units; snapping and the margin make checks and bounds at zero read cleanly |
| 0.2.18 | Calculus (`calculus.rs`): integral and derivative bind their variable in the sheet's own value map while the expression is worked out, then put back what was there, so the variable is the line's own; adaptive Gauss–Kronrod 7/15 (QUADPACK's nodes), split at the worst part until 1e-11 of the total, at most 2000 splits; Ridders' extrapolation of central differences (orders 1–4), first step 0.1·|x0| (0.1 at 0); polyroots by the dynamics module's Aberth roots. A name of the sheet's that is also a unit's symbol keeps reading as the name after a number (sheets use L, A, T for quantities), but the line warns when that happens, and brackets after a number are always units | Silent reinterpretation was the problem, not the rule: a warning names it without breaking sheets that use L or A as quantities |
| 0.2.17 | HVAC (`hvac.rs`): a state is (T, W), which mixing and sensible changes keep; ASHRAE 2017 ch. 1 ideal-gas relations (ε 0.621945; h = 1.006t + W(2501 + 1.86t); v = 0.287042(t + 273.15)(1 + 1.607858W)/p; wet bulb by eqs. 33/35, bisected, the ice root first near 0 °C; dew point by bisecting p_ws), no enhancement factor (about 0.4 % in W at 30 °C against real moist air); p_ws by IAPWS-IF97 above 0 °C and the IAPWS 2011 sublimation curve below; optional total pressure last; temperatures −100 °C to 200 °C. A new pack field, HVAC | The relations every HVAC engineer checks by hand, and the ones ASHRAE's tables use |
| 0.2.16 | Mechanical and structural (`mechanical.rs`): element by element like the other modules; plane stress with σz = 0 (Tresca takes the largest of the three differences); fatigue lines refuse a compressive mean stress; buckling switches at the slenderness √(2π²E/Sy); press_fit for one material from Shigley eq. 3-57 (checked against the two Lamé displacements); L10 in hours with the speed as revolutions (rpm and rad/s ÷ 2π, Hz as is); Lewis form factor from the 20° full-depth table, interpolated, 12 to 400 teeth. Marin factors stay on the sheet (the pack shows them), not hidden in a function | Fatigue numbers are judged line by line: the factors should show |
| 0.2.15 | Electrical (`electrical.rs`): real functions element by element like the other modules; impedances complex (isc3, ipeak take Z = R + jX; κ from its R/X), phasor functions take three complex values and give a complex vector. IEC 60028/60889 resistivities (Cu 1/58, Al 0.028264 Ω·mm²/m at 20 °C; α 0.00393 and 0.00403); a conductor temperature in plain K is read as absolute; the adiabatic k is a plain number in A·√s/mm² as tabulated (√s cannot be a unit, the dimensions being whole powers). The network and transformer impedances and K_T are written on the pack's sheet rather than hidden in functions, so each step of IEC 60909 shows | Short-circuit studies are read line by line by checkers: the standard's steps stay visible |
| 0.2.14 | Process and heat transfer (`heat.rs`): the same element-wise pattern as pipeflow. LMTD takes the two end differences (refused when of opposite signs), F by Bowman's 1-2 formula (with the R = 1 limit) after checking the hotter stream cools and the colder warms, neither past the other's inlet, F = 1 when one stream keeps its temperature; ε-NTU from Incropera Table 11.3 (crossflow both unmixed by its approximate formula); inverses for counterflow and one shell pass, refusing ε above the arrangement's limit; correlations refuse values outside their fitted ranges (Dittus–Boelter Re ≥ 10⁴ and Pr 0.6–160, Gnielinski Re 3000–5×10⁶ and Pr 0.5–2000, Churchill–Bernstein Re·Pr ≥ 0.2, Churchill–Chu Ra ≤ 10¹²); erf by its all-positive series below 2.5, erfc by Lentz's continued fraction above | Correlations used outside their range are a common error on calc sheets: refusing names the range instead of giving a confident wrong number |
| 0.2.13 | Pumps and fluids (`pipeflow.rs`): functions on values with units, element by element over vectors (one line gives a system curve), each argument's units checked by name. Colebrook solved by Newton on 1/√f from a start above the root; pipe_q exact by Colebrook rearranged for v (laminar by Hagen–Poiseuille when its Re ≤ 2300); ISO 5167-2:2003 Reader-Harris/Gallagher with flange tappings only (L1 = L2' = 25.4 mm/D, the small-pipe term below 71.12 mm), orifice_m iterates C(Re) to a fixed point from 0.6 and refuses flows outside §5.3.1; specific speeds dimensionless with ω (rpm and rad/s as they are, Hz × 2π) | Flange tappings are the common case; corner and D–D/2 tappings can follow if asked. Refusing out-of-scope values keeps a calc sheet honest about the standard |
| 0.2.12 | Signal processing (`signal.rs`): functions on vectors of samples, evaluated like other built-ins (after the sheet's own functions, so a sheet's own `rms(x) = …` still wins; module names are not refused as names of the sheet's own: `eval::reserved` lists only the core functions). FFT radix 2, Bluestein's chirp for other lengths (k² taken mod 2n); spectrum single-sided |X|·2/N; fpeak on the Hann-windowed spectrum with the three-line ratio δ = 2(m₊ − m₋)/(m₋ + 2m + m₊), exact for a windowed tone; THD on the Hann-windowed power, ±3 lines around each harmonic up to the 50th; Butterworth by prewarped bilinear transform into second-order sections, unit gain at 0 (low) or fs/2 (high), run from rest (matches scipy's butter + sosfilt); filter() refused when a root of a is outside the unit circle. The engineering modules' keys moved to a new Engineering tab, as the Math tab no longer fitted at 960 px | One function per operation with units kept is easier to read on a calc sheet than a toolbox of options; sections keep high orders accurate |
| 0.2.29 | A slider lives in the region's data (`slider: {lo, hi, step}` in the unit typed on the line) and moves by rewriting the line's number (`slider.rs`: `number` finds the literal and its char span only on a plain number-with-unit line, °C/°F minus folded in; `format` snaps from the low end with the step's decimals, e notation outside 1e-4..1e15). `Op::Slider`/`Op::Slide`; `Doc::preview` and the shell's `preview` command work the sheet out with an edit without making it, so a drag is many previews (one at a time, the latest value) and one `apply` on letting go. Default range 0..2v with the largest round step the value is on. | The text stays the only source of the value, so files, print and undo need nothing new; previews keep undo to one step per drag |
| 0.2.28 | A contour is worked out on a 41 × 41 grid in the engine, which also picks round levels (steps of 1, 2, 2.5 or 5 × 10ⁿ, about 10) and the lines at each by marching squares (a saddle split by the cell's mean, `contour.rs`); `ContourOut` carries the grid in the units shown, so the window only colours pixels and draws the given segments (a small image scaled up smoothly, a blue sequential ramp, lines dark or white by the level's place). `gn` is standard gravity as a unit; `g` after a number stays the gram, `g` alone the constant. An angular speed typed in rad/s or rpm over 2π drops its angle tag and reads in Hz, as ω made from 2πf already did. | Contours in the engine keep the window a viewer, the export a picture of the same drawing; 41 points a side keep a redraw under 10 ms |
| 0.2.27 | A study works the lines above it out again, once per value, in a fresh Env with the input held (`Env::held`: a line `Q = …` takes the held value, units checked); plots, checks, text and other studies are passed over, and the results are a table (a region's `table`, drawn like a table region). It needs the sheet, so `run_here` keeps an `Arc<Sheet>` only when a line starts with study. Statistics: quantiles by straight lines at q·(n − 1); norminv by Acklam then one Halley step (upper half by symmetry); t by the incomplete beta (Lentz) and bisection; gamma by Lanczos (g = 7). The window: `content-visibility: auto` on regions (with `overflow-clip-margin` so the kind tag and fold button still show; print measures its own copy), charts created in one batch a frame after the page is built (Chart.js reads computed style, which forced a restyle per plot), `field-sizing: content` for the line editor where the webview has it. FAMILY §13 is enforced by `crates/core/tests/public_words.rs`, which keeps the names as FNV-1a hashes so the list names nothing. |
| 0.2.26 | Numeric tools (`numeric.rs`): a symmetric matrix (or a symmetric K with a positive definite M, reduced by Cholesky) by cyclic Jacobi, which gives orthogonal vectors and exact real values; any other by balancing, Hessenberg reduction and the shifted QR algorithm (EISPACK's hqr), vectors by inverse iteration; results sorted by real part then imaginary, vectors scaled to a largest value of 1; at most 100 × 100. eig of a 1/s² matrix is tagged rad² so its square root shows in rad/s, not Hz. spline is natural (zero curvature at the ends) and straight beyond them; pchip by Fritsch–Carlson with three-point ends; interp2 bilinear, clamped to the grid. |
| 0.2.25 | Accessibility without a second UI: KaTeX writes MathML beside its HTML; ARIA names and roles on the controls that exist (menus as menu/menuitem, Steps as a tree, Tell me as a combobox with a listbox), a polite live region fed by toasts and by keyboard moves between lines (not clicks). Text size is the webview's own zoom (a Tauri command), not CSS zoom, which broke printing and the placement of menus and popups. The page keeps the light palette in the dark theme (it is paper; dark controls on it were unreadable). An axe-core run over every page, pane, tab, menu and dialog in both themes is part of the UI tests. |
| 0.2.24 | The editing aids live in one left pane at a time, opened from the bar (Mesh and Flow's layout): Steps is a clickable list of the calculation (not a guided wizard); the key rows left the ribbon for the Symbols, Functions and Units panes, and the ribbon keeps named buttons and one menu per field. Function groups come from the engine (`function_groups()` through `lists`), so a new module's functions appear in the pane and menu without UI changes. A pane click types into the line being edited, else opens the selected typed region and restores its last cursor, else starts a math region. |
| 0.2.23 | The icons are the family's (Datum Plan's sprite, recoloured to amber) plus Calc's own in the same style: 24×24, a 1.8 outline in currentColor, fills from the `--ic-*` tokens (light and dark), accents through `--ia`; the File bar sets them to white. Small windows follow Plan: whole ribbon groups fold into named buttons (never icons without names), the ribbon collapses with Ctrl+F1 (kept in localStorage), and under 1100 px the Variables panel opens over the sheet. At 100 % or less the page shrinks to the window's width (screen only; print is unchanged) | The family's apps should look and behave alike; a laptop window must show the whole page |
| 0.2.11 | Dynamic systems (`dynsys.rs`): a transfer function is an ordinary sheet function of one variable; the functions take it by name and read its body as a quotient of polynomials (float coefficients in SI, each polynomial with the dimension of its terms, so sums are unit-checked; s in 1/s, or plain when the whole function is in plain numbers). Other transfer functions of the same s are read through; common factors of top and bottom are divided out (a root of the top where the bottom's residual is below 1e-9 of its size). Roots by Aberth's method on a scaled copy, polished by Newton, clusters put at their mean; responses through the controllable form and a balanced matrix exponential (scaling and squaring, Taylor 20) of the augmented [[A, B], [0, 0]]; step figures bracketed by exact discrete stepping over 12 + 2n slowest time constants (doubled until settled), then found on the exact response; margins by a log sweep from a hundred times beyond the poles and zeros, widened to the gain's asymptotes, bisected, the smallest margin when several. Radians drop out of a transfer function's units | Functions on named functions keep the language small (no new statement), and units come through the algebra; exact responses need no step-size choice |
| 0.2.10 | .docx export in the engine: `omml.rs` writes the expression tree as OMML (names with subscripts, fractions, powers, roots, brackets, matrices, functions, property functions as h_water); `docx.rs` writes a stored zip (own CRC-32) with document, styles and media: title block table, headings, notes, equations with their results, checks, tables, plots (PNG from the window) and pictures; lines that are not one equation (solve, fit, ode, programs) as their text. Units and words are normal-text runs so other editors do not read them as commands. Web page from the window (`export.ts`): KaTeX MathML output, no fonts or scripts needed. Region flags `hide` (out of print and exports, still worked out, faint on screen) and `fold` (a heading's section off the screen, still printed), written only when true | Readers of the document get editable equations, not pictures; MathML keeps the web page small and self-contained; flags rather than new region kinds keep older files and versions working |
| 0.2.9 | `unit bbl = 158.987 L` defines a unit for the lines below: a thread-local list in `units.rs` (`custom_add`, `find` built-in first), cleared at the start of each run (each run has its own thread); refused when the symbol is a unit or a sheet name, absolute, zero or a vector. Templates are .dcalc files in the app's config folder (`templates/`, ids of letters, digits, - and _), saved from the open sheet with no date and revision A, listed on File › New; a new sheet from one keeps its regions and title block, dated today. The title block dialog's Use for new sheets saves company, client, by, checked and logo into Options, which fill every new sheet, pack and template | Units of a trade (barrels, kWh of fuel) without a new release; templates as plain sheets, so they open, save and diff like any other; the title block defaults reuse Options, which were already there |
| 0.2.8 | `ode x'' = rhs, … for t in a .. b from x = …, x' = …`: each equation for the highest derivative of a state; the states are the name and its lower derivatives (x'' → x, x'), each with a starting value whose units fix the state's (a bare 0 takes the derivative's units; derivatives must be their state's units per time). Dormand–Prince 5(4), rtol 1e-9, atol 1e-12 × each state's scale, at most 50,000 steps ("too fast to follow"). The solution (`ode::Solved`, in `Env.odes`) makes every state and each equation's own derivative a function of time, read by cubic Hermite between steps (its slope for the derivative); outside the range it says the range. The line shows the values at the end and a plot of the states with the first one's units, the axis in the end's unit | One line like solve, in the user's units; a function per state keeps later lines and plots simple; Hermite on the solver's own slopes keeps the 1e-7 accuracy between steps |
| 0.2.7 | `fit f(x) = model to xs, ys [for p (= guess), …]`: parameters are the names the sheet does not define (not the variable, not constants) or those listed. A model that is a sum of terms each proportional to one parameter is solved at once by least squares (Householder QR with column scaling, `solve::lstsq`), each parameter in y's units over its term's, shown as y-unit/x-unit^k when it is a power of x; otherwise Levenberg–Marquardt from guesses (which give the units), relative parameters, residuals scaled by the rms of y. Shows R², defines the parameters and f. Data in: `tabin.rs` reads tabs/semicolons/commas, decimal commas, quotes, a heading row "Q (m3/h)" or "H [m]" (m3 → m^3) and an optional unit row; Tauri `table_text` and `import_table`; pasting cells on the sheet makes a table, into a table cell fills from it. `points(xs, ys)` in a plot draws markers with their own x | One statement for polynomial and nonlinear fits, consistent with solve; units come from the data so the coefficients read in the user's units; the engine parses text so the window stays thin |
| 0.2.6 | Properties are functions, not a region: `water_<prop>(a, b)` takes any two of T, p, h, s, x told apart by their units (either order); `gas_<prop>(gas, T[, p])` names the gas first (air, N2, O2, Ar, CO2, H2, He, CH4), read before the arguments are evaluated. Physics in `fluids.rs` (pure, SI), unit handling in `propfn.rs`. Water: IAPWS-IF97 regions 1, 2, 3 (density by safeguarded Newton between auxiliary saturation densities), 5 and 4; (p, h) and (p, s) by Brent on T, wet steam inside the dome; IAPWS 2008 viscosity without μ₂, IAPWS 2011 conductivity with the industrial λ₂, IAPWS 2014 surface tension. Gases: NASA Glenn 7-coefficient cp/h/s (McBride, Zehe & Gordon 2002, valid from 200 K; air as a molar mix of N2/O2/Ar/CO2), dilute viscosity and conductivity as quartic fits in ln(T/300 K) to reference correlations (Lemmon & Jacobsen 2004 for air, N2, O2, Ar; Laesecke & Muzny 2017 and Huber et al. 2016 for CO2; Muzny et al. 2013 and Assael et al. 2011 for H2; Arp et al. 1998 and Hands & Arp 1981 for He; Quiñones-Cisneros et al. 2006 and Friend et al. 1989 for CH4), within 0.2 %. Outside the dome water_x is the thermodynamic quality | Functions keep a sheet readable (h_1 = water_h(T_1, p_b)) and work in plots, solve and programs; units make the argument order free; reference libraries were used only offline to fit and to check, nothing of theirs ships |
| 0.2.5 | Programs are their own region kind (`Kind::Program`, `prog.rs`): one statement per line, blocks closed by `end`, `x = …` assignments (drawn as ←), `if`/`else if`/`else`, `for x in a .. b` / `a, next .. b` / a vector, `while`, `break`, `return`. A first line `f(a, b) =` makes it a function (kept in `Env.progs`, its names local); otherwise it runs once and every name it sets, except loop names, is defined below. Each line is parsed by the ordinary statement parser, padded so error positions are positions in the region. Limits: 100,000 rounds per run, 1,000,000 per line for program functions (a plot calls them per point), 300 lines | Keeps the expression engine as is and gives engineers the if/loop they expect; `end` rather than indentation so a pasted program cannot change meaning |
| 0.2.4 | A matrix is a `Val` with `rows` set (entries row by row in `v`, one unit for all); a vector is a column (rows = 0). `*` is the matrix product, `/` only by a scalar, `^n` up to 64 and `^-1` the inverse; `inv`/`det`/`lsolve` by Gaussian elimination with partial pivoting (`solve::linear`), singular when a pivot is negligible beside its column. Limits: 10,000 entries, det up to 60 × 60, shown up to 12 × 12 | One unit per matrix covers stiffness, flexibility and most engineering matrices and keeps the unit algebra exact (det → uⁿ, inv → 1/u); mixed-unit matrices can wait |
| 0.2.2 | Each new pack gets an independent engineering check (equations, data, references) before release | It found two wrong section numbers and a note that quoted results which would go stale |

## 3. Roadmap

✅ done · 🔜 next · ⬜ later

| Version | Item | Status |
| --- | --- | --- |
| 0.1.0 | Shell from Plan (ribbon, File page, Options, help, Tell Me, themes), updater, CI and release workflows, logo | ✅ |
| 0.1.0 | Sheet document: regions, title block, page, undo/redo, `.dcalc` with a format version, recovery, recent files | ✅ |
| 0.1.0 | Print with the title block on every page, Page x of y, references at the end | ✅ |
| 0.1.0 | Hardening tests (failed edits, random edits, damaged files, speed gate) and UI tests | ✅ |
| 0.1.1 | Engine: units (about 200, NIST factors), parser, evaluator, LaTeX, solve (Brent), plot sampling; 23 test functions with about 450 assertions | ✅ |
| 0.1.1 | Worksheet: KaTeX maths, results with units and a unit menu, checks (PASS/FAIL, utilisation), solve and plot regions, Variables panel, errors on the line | ✅ |
| 0.1.2 | Table region (with formula columns), picture region (insert, paste, size), units/constants/functions list, print of tables and pictures | ✅ |
| 0.1.3 | The 10 calc packs with their tests; File › New from pack; notes after #; Copy Result, Copy as LaTeX; CSV export; screenshots; README; site.json | ✅ |
| 0.1.4 | Getting Started sheet; inputs keep their units; grouped numbers; packs convert in US units | ✅ |
| 0.1.5 | Hardening (limits, finite results, fuzz from the grammar), equations with their numbers, checks list, three more packs (shaft, tank, thermal expansion) | ✅ |
| 0.1.6 | Safe saving and file limits, UI error guards, packs 14–16 (pipe wall, column, cable drop), print summary of checks, figures per sheet, Duplicate and Insert Above | ✅ |
| 0.1.7 | Windows lists the publisher as Datum (family-wide change) | ✅ |
| 0.1.8 | Visitors' requests: complex numbers for AC circuits (View › Polar, re/im/arg/conj/polar), torque in N·m, AC circuit pack (17) | ✅ |
| 0.1.9 | Recovery per window (two sheets open at once), Discard that deletes, packs 18–19 (insulated pipe, fillet weld), upright j, no utilisation for absolute temperatures | ✅ |
| 0.1.10 | Save changes? before New/Open/pack/update; safer updates; review fixes (named recovery copy, lock age, typed torque, unit after brackets); Getting Started with torque and complex numbers | ✅ |
| 0.1.11 | Complete frequency-domain work (∠ phasors, par, db, complex trig and tables, Bode plots on log axes, RC filter pack 20); ω in rad/s, Hz ↔ rpm right; named units for every kind; Other unit… | ✅ |
| 0.1.12 | Windows install check in CI and before every release (tests_win): install over the previous release, publisher, .dcalc association, the real window through WebView2's debugging port, recovery after a crash, uninstall | ✅ |
| 0.2.0 | Exact fractions (View › Fractions); simplify, expand, factor (sym.rs) | ✅ |
| 0.2.1 | Materials from Datum Atlas: material regions (252 materials, kept in the sheet), µΩ and nΩ | ✅ |
| 0.2.2 | Packs 21–25: bolted flange, tank heating time, three-phase power-factor correction, helical spring, flat belt drive; angles put in as radians | ✅ |
| 0.2.3 | Several equations solved together (Newton from guesses, with units); parallel-pipes pack (26) | ✅ |
| 0.2.4 | Vectors and matrices with units: multiply, transpose, inverse, determinant, linear systems | ✅ |
| 0.2.5 | Small programs in a region: if/else, for, while, with limits; pipe-regimes pack (27) | ✅ |
| 0.2.6 | Thermophysical data: water and steam (IAPWS-IF97), air and common gases as functions of T and p; Rankine pack (28) | ✅ |
| 0.2.7 | Data in: paste or import CSV into tables; curve fitting (linear, polynomial, exponential); pump-test pack (29) | ✅ |
| 0.2.8 | Differential equations with units, plotted over time; tank-drain pack (30) | ✅ |
| 0.2.9 | Custom units, sheet templates, a saved company title block | ✅ |
| 0.2.10 | Export to .docx and HTML, collapse or hide regions, polish | ✅ |
| 0.2.11 | Dynamic systems: transfer functions G(s) with units; poles, zeros, step and impulse responses, overshoot, rise and settling times, margins; DC motor speed-control pack (31) | ✅ |
| 0.2.12 | Signal processing: spectra, rms, THD, Butterworth filters, difference equations, integrals of samples with units; motor-current harmonics pack (32); Engineering ribbon tab | ✅ |
| 0.2.13 | Pumps and fluids: friction factor, pipe pressure drop and flow, specific speeds, orifice plates by ISO 5167-2, pressure-wave speed; orifice-meter pack (33) | ✅ |
| 0.2.14 | Process and heat transfer: LMTD with the 1-shell-pass F, ε-NTU (counter, parallel, shell, cross) and inverses, Nusselt correlations (Gnielinski, Dittus–Boelter, Churchill–Bernstein, Churchill–Chu), erf/erfc; double-pipe exchanger pack (34) | ✅ |
| 0.2.15 | Electrical: conductor resistance, voltage drop, IEC 60909 short-circuit currents, adiabatic cross-section, power-factor correction, symmetrical components, line constants, synchronous speed; short-circuit pack (35) | ✅ |
| 0.2.16 | Mechanical and structural: von Mises, Tresca, principal stresses, Goodman/Gerber/Soderberg, Euler/Johnson buckling, Lamé and press fits, L10 life, Lewis bending; shaft-fatigue pack (36) | ✅ |
| 0.2.18 | Calculus: integral and derivative of an expression in a named variable, with units; polynomial roots; the unit/name clash warned, brackets force units | ✅ |
| 0.2.19 | Optimisation: minimize/maximize over a range, or from guesses with constraints; least-mass box-beam pack (38); a target value is found with solve | ✅ |
| 0.2.20 | Fix: a vector of powers (from a one-row table) works entry by entry | ✅ |
| 0.2.21 | Hardening: inputs of every kind (one-row columns, blank cells, failed names) and accuracy against references (841 cases); the formula-row hint; % columns; formula-only tables; pack 39, the compressor data sheet with performance maps | ✅ |
| 0.2.22 | Hardening, continued: crashes and freezes (step 4 done: call and time limits, a panic stays on its line; step 5 done: calculation off the window thread, redraw only what changed, undo memory budget; step 6 done: error messages say what to write instead) | ✅ |
| 0.2.23 | UI: two-tone icons (one per meaning), File › Home in sections (packs with pictures, field chips and a search; Recent as cards), Import on the File bar, a File bar that fits any height, ribbon groups that fold into named buttons and a collapsible ribbon (Ctrl+F1), the Variables panel over the sheet and the page fitted to the width on small windows | ✅ |
| 0.2.24 | The left bar and panes: Steps (numbered, click to go, arrows, search), Variables (where defined and used), Checks (failures first, count on the bar), Symbols, Functions by field, Units; the ribbon's key rows replaced by named buttons and field menus; Escape closes menus | ✅ |
| 0.2.25 | Accessibility: MathML from KaTeX, ARIA names and roles, dialog focus trap, :focus-visible, F6 between areas, live regions, contrast and a text-size option, forced colours and reduced motion, an axe check in the UI tests | 🔜 |
| 0.2.26 | Curves, grids and eigenvalues (`numeric.rs`): spline, pchip, interp2, eig and eigvecs with units | ✅ |
| 0.2.27 | Statistics and special functions (`stats.rs`), parameter studies (`study … for x in …`), a faster window for long sheets, a repository test for the family's naming rule | ✅ |
| 0.2.28 | Contour plots (`contour z for x in a .. b, y in c .. d`), standard gravity as a unit (`gn`), rad/s ÷ 2π in Hz | ✅ |
| 0.2.29 | Sliders on input lines: drag to work the sheet out live, one step to undo | ✅ |
| 0.2.30 → | More numeric tools, one per release: spreadsheet files; locked regions | ⬜ |
| 0.2.17 | HVAC: psychrometrics (W, RH, dew point, wet bulb, enthalpy, volume, density, T from h; p_ws over water and ice) and rectangular ducts; AHU cooling-coil pack (37). Completes the engineering modules | ✅ |
| 1.0 | Validation report, user guide, signed installer | ⬜ |

## 4. Session log

### 2026-10-28: Session 1 (plan + 0.1.0)
- Read the hub brief, CLAUDE.md, MEMORY.md, FAMILY.md and Datum Plan's code; wrote `docs/PLAN-0.1.md`.
- Built the skeleton from Plan: workspace, `crates/core` (sheet document with ops, undo/redo, tolerant reader, hardening tests), `src-tauri` (commands, options, recovery, recent, updater with `REPO = Edgar-Mendonca/Datum-Calc`), the window (ribbon with the seven Calc tabs and a Format contextual tab, File page, Options, Print, Roadmap, ? help, Tell Me, themes), amber tokens, the logo and Windows icons, CI and release workflows, docs.
- Checked in the real app under Xvfb: File page, a new sheet, typing equations (Enter starts the next), a text region, Ctrl+S to a `.dcalc`, reopening it from the command line, the print preview. Fixed: Plan's `.page`/`.rtext`/`.pwrap small` CSS rules clashed with the sheet; the title block grid; the editor closing when the ribbon was clicked.
- Checks: clippy clean, 4 hardening tests, 34 UI tests.
- Released 0.1.0 (the release workflow had to run once on a push trigger to be registered; tag pushes are blocked from the session).

### 2026-10-28: Session 1, continued (0.1.1, the engine)
- Engine: `units.rs` (about 200 units, NIST factors, absolute temperatures, display ladders), `parse.rs` (Pratt parser, units after numbers, statements), `eval.rs` (dimensions, functions, constants, vectors, checks, solve, plot, Variables), `latex.rs`, `solve.rs` (Brent). Tests: every unit factor, temperatures, dimension errors, display, LaTeX, Colebrook by solve, a whole pump sheet; `tests::packs`: every pack against its hand calculation; fuzz and speed hardening tests.
- Window: KaTeX maths with results, a unit menu on every result, PASS/FAIL badges with utilisation, errors with the wrong part underlined, Chart.js plots, the Variables panel, counts in the status bar; printed sheets show the same.
- Checked in the real app with a full pump sheet (results, check, a dimension error, plot and the solved operating point 115.5 m³/h = √(40/0.003), worked by hand).
- Checks: clippy clean, 23 engine tests, 50 UI tests.
- Released 0.1.1.

### 2026-10-28: Session 1, continued (0.1.2, tables and pictures)
- Engine: table regions (columns → vectors, units per column, formula columns), names defined by tables in the Variables panel; the constant/parameter fix for units after numbers.
- Window: table view and editor, picture regions (insert, paste, size, caption), the units/constants/functions list, printing of both.
- Checked in the real app: a pump curve table (editing a cell, Enter down, Done) and its formula column in kW; the print preview over two pages.
- Checks: clippy clean, 24 engine tests, 63 UI tests.
- Released 0.1.2.

### 2026-10-28: Session 1, continued (0.1.3, the convention build)
- Ten calc packs with hand values worked out first (independent Python evaluation of the same formulas) and a test each: all ten matched on the first run.
- Notes after # on a line; File › New with the packs grouped by field; right-click menu (Copy Result, Copy as LaTeX, Mark as Input); CSV export of inputs, results and checks.
- Screenshots (1440×900) of a pack, the printed sheet and the units in the real app; README and site.json updated.
- Checks: clippy clean, 36 engine tests (11 for the packs), 67 UI tests, cargo deny.
- Released 0.1.3.

### 2026-10-28: Session 1, continued (0.1.4)
- The user asked to stop after 0.1.3 and assess, then to build 0.1.4 first.
- Went through every pack in SI and US units (`--example packs`): inputs now keep their typed units, large numbers are rounded and grouped, packs pin units only for moments, torque, kVA and kvar.
- The Getting Started sheet (with its own test) opened from File › Home and Help.
- Checked in the real app: the sheet opens and works out with no errors; the updater found 0.1.3 as the latest release.
- Released 0.1.4. Not tested: a clean Windows PC, the real Save as PDF dialog, an update from one release to the next on Windows.

### 2026-10-28: Session 1, continued (0.1.5, a bigger release)
- The user was unwell and asked for a self-checked, hardened, larger release (three or four versions in one).
- Hardening: a probe of extreme lines found a stack overflow (deep brackets), a range-count overflow, unit powers silently capped at 127 and inf results shown as blank; the new grammar fuzz test found an i8 negate overflow. All fixed with limits and tests; 108,000 random sheets in debug and a full release-build run passed.
- Features: View › Numbers (substituted equations, saved and printed), the checks list in the side panel, packs 11–13 (shaft, tank, thermal expansion) with hand values first. The shaft pack found the angle-tag root bug.
- Self-check: all 14 sheets rendered in the built window in SI with Numbers and in US units (no errors, warnings, KaTeX failures or overflowing lines), a look by eye at the new ones; the real app under Xvfb for Numbers on screen and in print, a damaged and a non-sheet file, and the dark theme.
- Checks: clippy clean, 44 engine tests, 71 UI tests, cargo deny.
- Released 0.1.5. Still not tested: a clean Windows PC, the real Save as PDF dialog, an update from one release to the next on Windows.

### 2026-10-28: Session 1, continued (0.1.6)
- The user asked to keep going the same way: self-checked, hardened, several features in one release.
- Hardening: atomic save (temporary file and rename) with a test that a failed save leaves the sheet untouched; file size and content limits; lossy reading of damaged bytes; every pack saved, reopened and damaged 300 times; ErrorBoundary guards (a UI test with malformed engine output showed the Variables panel could blank the window; `ratio()` and the guards fixed it); 72,000 more random sheets and a release-build run.
- Features: packs 14–16 (pipe wall thickness, Euler column, cable voltage drop) with hand values first; print summary of checks; View › Figures; Duplicate (Ctrl+D) and Insert Above (Ctrl+Shift+M).
- Self-check: the packs in SI and US (`--example packs`) found a percentage check reading 0.0095 ≤ 0.03, ohm/km turning into base units and cP into Pa·s on a US sheet, US head in ft²/s² and a pinned kN on the Euler load; all fixed. All 17 sheets rendered in the built window in SI with Numbers and in US units without errors or overflow; the real app checked for the pack list, the print summary with a FAIL and the page count.
- Checks: clippy clean, 49 engine tests, 77 UI tests, cargo deny.
- Released 0.1.6. Still not tested: a clean Windows PC, the real Save as PDF dialog, an update from one release to the next on Windows.

### 2026-10-29: Session 1, continued (0.1.7)
- Family-wide change: the Windows publisher is "Datum" (`bundle.publisher` in `tauri.conf.json`); the copyright stays "© 2026 Edgar Mendonca". No other file writes the publisher. Noted in `docs/FAMILY.md`.
- The convention fixes move to 0.1.8.
- Released 0.1.7.

### 2026-10-30: Session 1, continued (0.1.8)
- The user asked to keep going with 0.1.8 the same way. Two visitors had opened issues: complex numbers for AC circuits (#1) and N·m as a unit of torque (#2); both went into 0.1.8, and the convention fixes moved to 0.1.9.
- Torque: N·m, kN·m, N·mm, MN·m, lbf·ft, lbf·in, kip·ft in the unit menu; a force times a length reads in N·m automatically. Every pack's output in SI and US was compared before and after: no change.
- Complex numbers: `4j`, `j`, units after brackets, complex arithmetic and functions, polar form, real-only errors elsewhere; pack 17 (AC circuit) checked against a hand calculation.
- Self-check: all 18 sheets rendered in the built window (SI with Numbers, and US) without errors or overflow; the AC sheet looked at by eye in both forms, which found KaTeX spacing a minus after ∠ as subtraction (fixed with a group). A probe of edge cases found 0^(1j) giving 0 and re() of a temperature losing °C (both fixed).
- Checks: clippy clean, 52 engine tests, 80 UI tests, cargo deny; 24,000 more random sheets (three seeds in release, one in debug) with complex values in the grammar.
- Released 0.1.8. Still not tested: a clean Windows PC, the real Save as PDF dialog, an update from one release to the next on Windows.

### 2026-10-30: Session 1, continued (0.1.9)
- The user asked to keep going with 0.1.9. No new visitor issues; reading the shell for what a clean Windows PC would meet found that two windows (two sheets double-clicked in Explorer) shared one recovery copy and deleted each other's, and that Discard in the recovery box never deleted the copy.
- Recovery per window with a lock file; tried in the real app under Xvfb: crashed window's copy offered and recovered (sheet intact), a running window's copy never offered, kill -9 then restart, Discard, a 0.1.8 copy, two windows at once.
- Packs 18–19 (insulated pipe, fillet weld) with hand values first; the weld pack renamed to f_vw_d, F_w_Rd so subscripts read as in EN 1993-1-8.
- Upright j in equations; no utilisation for checks on absolute temperatures (found writing the insulation pack).
- Checks: clippy clean, 54 engine tests, 82 UI tests, cargo deny; all 20 sheets rendered in SI with Numbers and in US without errors or overflow; 18,000 more random sheets in release.
- Released 0.1.9. Still not tested: a clean Windows PC, the real Save as PDF dialog, an update from one release to the next on Windows.

### 2026-10-30: Session 1, continued (0.1.10)
- The user asked to keep going with 0.1.10; no new visitor issues. Reading the window code for what a Windows user meets found that New, Open, a pack, a recent sheet, Getting Started and an update replaced unsaved work without asking (only closing asked): fixed with one guard, and UI tests for it.
- Updater: checksums required; a recovery copy written before the installer takes over. Saved names get .dcalc.
- An independent review of the 0.1.8–0.1.10 diff (a fresh read-only agent) found: Recover/Discard acting on a different copy than shown, a lock-file race, typed N·m losing its reading, (F/A) MPa multiplying. All fixed with tests; the named-copy fix tried in the real window with two copies and two windows (screenshots checked: which button was clicked matters, the box is centred on its text).
- Checks: clippy clean, 54 engine tests + 1 shell test, 86 UI tests, cargo deny; every sheet rendered in SI with Numbers and in US; 12,000 more random sheets.
- Released 0.1.10. Still not tested: a clean Windows PC, the real Save as PDF dialog, an update from one release to the next on Windows.

### 2026-11-01: Session 1, continued (0.1.11)
- The user passed on the two visitor reports again (complex numbers for frequency-domain circuits; torque as N·m, not J or m²·kg/s) and asked for a full, generic solution in the next update. Both basic cases had shipped in 0.1.8; this release completes them.
- Frequency domain: ∠ phasors, par, db, complex trigonometry, complex tables, log-axis plots with decade labels, RC filter pack (hand values first). Units: ω in rad/s via `Val.w`, cycles ↔ radians conversion, named units for any kind, Other unit…
- The independent review found seven issues (1/(2π) taken as 2π, ω plot axis ×2π, ω and f on one plot, bare degrees after ∠, ∠ inside a power, log axis over °C, labels like 1/(m·s) that could not be typed back); all fixed with tests, including a round-trip of every automatic label over 624 kinds.
- Caught on the way: putting an angle tag on ω made every ratio built from it show in degrees; replaced by a display-only mark. Heat flux came out as kg/s³ from the naming rule; usual units moved into the ladder.
- Checks: clippy clean, 57 engine tests + 1 shell test, 89 UI tests, cargo deny; every earlier pack prints exactly as in 0.1.10; all sheets rendered in SI with Numbers and in US; the RC filter's Bode plots looked at by eye; 18,000 more random sheets with the new syntax; an independent review of the diff.
- Released 0.1.11. Still not tested: a clean Windows PC, the real Save as PDF dialog, an update from one release to the next on Windows.

### 2026-11-01: Session 1, continued (wording cleanup, no release)
- Family-wide cleanup of comments naming commercial products: none in Calc (the comments copied from Plan were already neutral); the bare "Polish" comment in styles.css now says what the block does. README and NOTICE end with: "Product and file-format names are trademarks of their owners and are used only to describe file compatibility." No functional change, so no version bump.

### 2026-11-11: Session 1, continued (0.1.12)
- After a break, the user cannot test on Windows and asked for a roadmap; agreed: 0.1.12 a Windows check in CI, then 0.2 (exact maths, materials, packs), 0.3 (matrices, ODEs, CSV), 0.4 (programs, templates), 1.0 (validation report, guide, signed installer). The school-maths, Chinese and browser ideas are parked in the hub (the user files them there; this session has the hub read-only).
- tests_win/smoke.ps1 and ui.cjs, run on windows-latest in CI and in release.yml. The first runs found: WebView2's environment variable ignored (fixed by making the window in setup); the test comparing KaTeX text with spaces (compare without). Everything else passed on real Windows the first time: install over 0.1.11, publisher, association, a double-clicked sheet, the guard, print preview, recovery after a crash, Discard, a pack, uninstall.
- Also merged the user's README family table (3 Nov) and pointed its icons at the hub.
- Released 0.1.12. Still not tested by a person: the real Save as PDF dialog and the in-app download of an update (the install step of an update is tested).

### 2026-11-11: Session 1, continued (0.2.0)
- Exact maths: sym.rs (rationals, polynomials, RatF with reduce, factor by rational roots), simplify/expand/factor lines and kept expressions, View › Fractions (`Sheet.exact`), Math › Algebra keys, help and glossary.
- The independent review found an out-of-memory abort from nested powers (degree now capped at 1000 in mono_mul and pow), u32 exponent wraparound, an unchecked i128 multiply in factor, ambiguous text for fractions, stale kept expressions after a redefinition, and names the sheet would refuse taken for symbols; all fixed with a regression test.
- Self-check: hand-worked cases, a property test (1,000 random polynomials: factors multiply back, (p·q)/q = p), a speed test of adversarial inputs (a constant with thousands of divisors capped the root search), the algebra sheet looked at in the window, every pack unchanged, 18,000 random sheets with the new functions, an independent review.

### 2026-11-11: Session 1, continued (0.2.1)
- Datum Atlas read (public, MIT): 252 materials, property ranges with sources, all marked draft. Built Calc's library with tools/materials.py (Atlas 45de29b), material regions, the picker and datasheet, the materials command, help, glossary, NOTICE.
- The independent review confirmed every unit mapping and found: a rename dropping a material named only by id, duplicate suggested names silently replacing values, % lost on US sheets, a trailing space breaking the name; fixed with tests. My commit had swept in the reviewer's scratch example (git add -A while it ran): removed in the next commit; keep reviewers' scratch files out of the repository (they are told to, but a commit can catch one mid-run).
- Self-check: every material in SI and US, S355 by hand, kept values over the library, damaged data, UI tests on the real library, the datasheet and picker looked at; the picker's suggested name follows a new material unless typed.

### 2026-11-11: Session 1, continued (0.2.2)
- Packs 21–25 with hand values first (scratch generator /tmp/claude-0/packs/gen.py, not committed, as before). Pinned units only where the automatic choice misleads (N/mm, rpm, kVA, kvar); the rest converts in US units.
- An independent engineering check agreed with every equation and result; fixed Shigley section numbers (§10-1 to §10-3; §17-1/§17-2), a note quoting fixed results, an ambiguous constant (A in MPa·mm^m), and a tank whose losses were too small to matter (U 0.5 → 5).
- Looking at the belt sheet with numbers found e^(0.3·162.7°): substituted angles now in radians.

### 2026-11-18: Session 1, continued (0.2.3)
- The user compared Calc with other calc-sheet tools (in conversation only) and agreed a roadmap: 0.2.3–0.2.10 close the gaps, then engineering modules from 0.2.11, keeping the numbering. Browser version and school maths dropped for now.
- Systems of equations: parser (`for x = guess, …`), Newton solver with units, `solve::linear` (Gaussian elimination, also for 0.2.4), all unknowns registered as names and in the Variables panel; parallel-pipes pack with hand values.

### 2026-11-18: Session 1, continued (0.2.4)
- 0.2.3 review: two solver defects fixed before its release (unknowns of very different sizes rejected; an equation zero at the guess held to one SI unit). Relative unknowns, per-step term scaling, column-relative pivots.
- 0.2.4 review: outer products capped at 10,000 values; one row-equilibrated LU (`solve::Lu`) for lsolve, inv, det and the equation solver (singular judged per column after row scaling, det 0 when singular); det refuses unit powers over 60; m¹² draws as one superscript; solve refuses vector sides; matrix functions refuse absolute temperatures; a number is a 1 × 1 matrix.
- Vectors and matrices with units: literals with a unit after, indexing, product, powers, inverse, det, lsolve, transpose, identity, dot, cross, norm, rows, cols; bmatrix display; `units::named` tries powers ±1, ±2 of named units so det of kN/m reads N²/m². Fuzz grammar writes matrices; a UI test checks a matrix draws.

### 2026-11-19: Session 1, continued (0.2.5)
- 0.2.4 released after the review fixes; the earlier CI failure was a macOS runner GitHub never assigned (re-run once, green).
- 0.2.5 review fixes: every loop round counts into `Env.steps` for the line (plot and solve stop at 1,000,000 and the line shows the error); `f(x) = …` replaces a program function; function locals restore `exprs` too; names with primes; a failed top-level program restores what it set; `Env.unset` for names set only on a path not taken; character offsets after keywords; Tab/Shift+Tab on selected lines with undo.
- Programs: `prog.rs` (parse and run), `Kind::Program`, program functions in `Env.progs`, `range_vals` shared with range lines; ribbon Insert › Program, Tab indents, Enter is a new line; help and glossary; pipe-regimes pack (friction factor by regime, hand values); fuzz writes programs.

### 2026-11-20: Session 1, continued (0.2.6)
- 0.2.5 released after the review fixes (8 findings).
- 0.2.6 review fixes: within 0.01 K of the critical point `rho3` scans for the roots when the auxiliary brackets fail (the branches meet near ρc); (p, h)/(p, s) clamp T and accept a target at an end of the range; NASA Glenn coefficients (N2 and air were extrapolated below 300 K); built-in check before drawing water_/gas_ names; the gas drawn by its library id; ideal gas needs T, p > 0; no x below the triple point; x is a plain number (an angle is not); cp, w, k refused at the critical point.
- Thermophysical data: `fluids.rs` (IF97, transport, saturation, gases), `propfn.rs` (arguments by units, vectors element by element), drawn as h_water(T, p) and c_p,CO₂(T); Math › Properties keys; help and glossary; Rankine pack with independent IF97 values; tests against the IF97 and viscosity verification tables; property fuzz. A grid of 1,500 states agreed with two other IF97 implementations to 10⁻¹⁰ % (region 3 saturation to 10⁻⁵ % against implementations that use the backward equations there).

### 2026-11-20: Session 1, continued (0.2.7)
- 0.2.6 released after the review fixes (9 findings).
- 0.2.7 review fixes (15 findings): fitted functions keep their values (`Env.fitted`, bound while the function runs); held names said; absolute y gives an absolute intercept; LM: at most 5,000 points, a 3,000,000-evaluation budget, an error when it does not settle or a parameter does not move the model, no Jacobian copy per damping step, the guess's unit for display; listed parameters checked (in the model, not twice, not the variable); NaN data said; R² "—" when all y are equal; round-off snapped to 0. tabin: separator by the most common count with title lines left out, pasted text without tabs is one column, decimal commas only on evidence, thousands separators, quote-aware rows (line breaks), `\r` line ends, "12 m" cells are data; UTF-16 files; the paste replaces only an untouched table; sheet paste needs the same tab count on every line. Vectors (not matrices) may hold absolute temperatures, also `[20, 30] °C`.
- CI's clippy (Rust 1.100) was newer than the container's (1.97) and failed on a lint the local gate passed: `rustup update stable` before the gate keeps them the same.
- Data in and fitting: `tabin.rs`, Insert › From CSV, paste from a spreadsheet; `fit` statement (linear least squares and Levenberg–Marquardt), `solve::lstsq`, `points()` on plots; pump-test pack (fit, system curve, operating point; numpy/scipy values); fuzz of pasted text and fit lines.

### 2026-11-20: Session 1, continued (0.2.8)
- 0.2.7 released after the review fixes (15 findings; the first CI run caught a lint the older local toolchain missed).
- 0.2.8 review fixes (9 findings): a failing trial stage shortens the step (the error, with its time, only at the shortest step); unit positions on ode/fit lines found by the parser's own unit reader; derivative units checked every call; a work budget (steps × states); a program function replaces a solved state; tolerance scale from the starting value, else the first rate × span, else 1 SI unit; Dormand–Prince dense output (Hairer's coefficients) instead of Hermite; bare 0 beside an absolute temperature refused, bare 0 at either end; the variable cannot be a state or carry primes; duplicate starting values; the end of the range in its typed unit.
- Differential equations: `ode.rs` (Dormand–Prince with Hermite reading), `Stmt::Ode`, states as functions, the end values and a plot on the line; primes drawn as primes; words in unit position (1 s) stay units on ode and fit lines; `ode` key on the Math tab; tank-drain pack checked against Torricelli's exact solution; tests against exact solutions (decay, spring, cooling in °C, a coupled pair).

### 2026-11-20: Session 1, continued (0.2.9)
- 0.2.8 released after the review fixes (9 findings).
- 0.2.9 review fixes (10 findings): the definition shows its value once; keywords, function names and names anywhere on the sheet (`later`) are refused as unit symbols; units used above their line say so (`later_units`, also for a display unit); sheet units in the unit menu (`units::custom_like`); too-large units said. Templates keep their units, figures and paper (`title_defaults` apart from `fresh`), ids keep `_`, names that collide as files get a suffix, Windows device names avoided, unreadable templates listed; replace and delete ask first; the save dialog stays open on failure; Options shows client and checked.
- Custom units (`Stmt::UnitDef`, `units::find`), templates (`templates`, `save_template`, `new_from_template`, `delete_template`; File › New › Your templates; Save as template dialog), the company title block (Options `client`, `checked`; Title block › Use for new sheets). The disk allowance filled during the toolchain update: `cargo clean` freed 31 GB; build checks of the shell use `cargo check` where linking is not needed.

### 2026-11-20: Session 1, continued (0.2.10)
- 0.2.9 released after the review fixes (10 findings).
- Export to a .docx document (`omml.rs`, `docx.rs`, Tauri `export_docx`) and to a web page (`ui/src/export.ts`); checked by reading the zip back in a test and by rendering packs to PDF with an open-source office suite in the container (its maths module installed for the equations). Hide in print and fold sections (Region `hide`, `fold`; ribbon, context menu, the fold arrow); print leaves hidden regions out.
- Review fixes (18 findings): XML-safe text (control characters dropped), pictures told from their bytes and sent upright by the window (it draws each picture region to a PNG, which turns photos by their orientation tag and reads GIF/SVG), plots of folded sections drawn for the export (`unfoldAll` in store.ts), the sheet's own units handed to the export through `SheetOut.units`, page sizes (A4, A3, Letter, Legal) and margins from the sheet, picture widths from the region, title block with client, logo and the sheet name for an empty title, summary of checks, material tables, table errors, references at the end, OMML runs with `m:nor` only, a valid zip date; folding: only headings fold (engine refuses others, a style change unfolds), arrow keys and Move step over a folded section, inserts go after it, a region chosen inside it unfolds it; hidden regions left out of the summary, CSV and text file.
- The export is named by its format everywhere (File › Export › Document, ".docx document", "word processor"), never by a word processor's product name (FAMILY §13).
- This completes the plan 0.2.3–0.2.10 agreed on 18 Nov; next are the engineering modules from 0.2.11.

### 2026-11-20: Session 1, continued (0.2.11)
- 0.2.10 released after its review fixes. The user said start, so the engineering modules began with dynamic systems.
- `dynsys.rs` with fifteen functions (poles, zeros, dcgain, step, impulse, overshoot, risetime, settling, peaktime, wn, zeta, pm, gm, wgc, wpc), Math › Dynamics keys, the help card, a glossary entry; pack 31, DC motor speed control (field Control), designed in scipy (Kp 0.5 V·s, Ki 5 V: overshoot 2.23 %, settling 0.445 s, phase margin 70.6°).
- Found on the way: inside G(s), `kg/s` is kg over the variable s, and a sheet name such as m makes `N/m` divide by it (as everywhere on the sheet); the units error now says to give such values their own lines.
- Review fixes (9 findings): huge times no longer hang the matrix exponential (refused past 1,100 squarings or on overflow); the augmented matrix is balanced (Parlett–Reinsch) before e^(Mt), which makes a 20th-order lag right (0.3601, not −5×10¹⁴); the step horizon is 12 + 2n slowest time constants, doubled until the last tenth is within 2 %, and the figures are bracketed by samples then found on the exact response (bisection, golden section), so repeated and lightly damped poles are right; the margin band widens to the gain's asymptotes; a transfer function in plain numbers is always plain (1/s too); rise time never negative, a constant gain refused; repeated roots put at their cluster's mean, conjugates paired by nearest match, common factors cancelled by dividing them out (residual test 1e-9).
- Checks: 102 engine tests (scipy, textbook and exact figures, errors, the review's hard cases, the pack), fuzz with transfer functions (found a self-calling transfer function overflowing the stack: now depth-limited), 122 UI tests.

### 2026-11-28: Session 1, continued (0.2.12)
- 0.2.11 released after its review fixes. The container was new: Rust updated to 1.100, cargo-deny, node packages and numpy/scipy installed again.
- `signal.rs` with fifteen functions (fft, ifft, spectrum, freqs, fpeak, rms, std, thd, lowpass, highpass, filter, movmean, conv, trapz, hann); pack 32, motor current harmonics (field Electrical): 10 A at 50 Hz with 1.5 A of 5th and 1 A of 7th, sampled at 5 kHz for ten cycles (rms 7.185 A, THD 18.03 %).
- The Engineering tab (Properties, Dynamics, Signals) replaced those groups on the Math tab, which no longer fitted at 960 px.
- Review fixes (9 findings): angular frequencies read as cycles (÷2π for rad/s, rpm, 2π·f) in sampling rates, fundamentals and cut-offs; THD from 7 cycles, the fundamental found within 5 % of f1 and placed between lines, harmonics at its multiples (searching each harmonic picked up leakage where none was); constant signals refused (std ≤ 1e-12 of the largest value); transform round-off below 1e-12 of the largest value set to zero; module names no longer refused for program functions or exact-maths symbols (`eval::reserved` is the core list); help says spectrum has no window; moving mean wider than the signal covers it; results checked finite, rms and std scaled. `cargo update` for RUSTSEC-2026-0592 (url) and -0594 (cookie). The new container also needed the GTK/WebKit dev packages for workspace clippy.
- Checks: 106 engine tests (numpy and scipy figures, errors, the review's cases, the pack), fuzz with signal functions, 124 UI tests.

### 2026-11-28: Session 1, continued (0.2.13)
- 0.2.12 released. A Datum-Calc cloud environment was created with a setup script (GTK/WebKit dev packages, Rust stable, cargo-deny, npm ci), so new sessions start ready; this session moved onto it.
- `pipeflow.rs` with ten functions (fdarcy, pipe_dp, pipe_q, fhead, ns, nss, orifice_C, orifice_eps, orifice_m, wavespeed); pack 33, orifice plate flow meter (field Process): 60 mm in 102.26 mm at 25 kPa, water at 20 °C and 4 bar, 12.954 kg/s, C 0.6088.
- Reference values from Python on its own (scipy brentq for Colebrook, the ISO equation written again, iapws for water); my from-memory Colebrook reference values were off in the 4th figure, so every reference now comes from code.
- Review (1 defect, 5 smaller): pipe_q went backwards across the friction factor's jump at Re 2300 (no flow gives a Δp in that band): the flow is now held at Re 2300 there; κ checked (1 to 2); orifice_m gives 0 at Δp = 0; the help says a plain 1/s reads as revolutions a second; Flow keys insert empty brackets like the others; signal and flow functions drawn upright (\operatorname, underscores escaped). The review confirmed ISO 5167-2 and Colebrook over their whole ranges.
- Checks: 110 engine tests, fuzz with flow functions, 125 UI tests.

### 2026-12-03: Session 1, continued (0.2.14)
- 0.2.13 released. The new Datum-Calc environment kept this container (setup already in place).
- `heat.rs` with fifteen functions (lmtd, lmtd_F, eff_counter, eff_parallel, eff_shell, eff_cross, ntu_counter, ntu_shell, nu_dittus, nu_gnielinski, nu_cyl, nu_vplate, nu_hcyl, erf, erfc); pack 34, double-pipe heat exchanger (field Process): 0.3 kg/s heated from 15 °C by 0.4 kg/s at 80 °C, 25/22 mm copper tube in a 40 mm pipe, 6 m: U 1358 W/(m²·K), Q 28.74 kW, cold outlet 37.92 °C.
- Caught while probing: ntu_counter had refused ε ≥ 0.5 at Cr = 1 (that is parallel flow's limit; counterflow approaches 1).
- Review fixes (9 findings): lmtd_F refused streams that do not exchange heat with each other (it had returned F for heat flowing from cold to hot, and 1 without checks for a constant-temperature stream) and a mix of temperatures and differences; eff_* and ntu_* with exp_m1/ln_1p (crossflow at Cr 1e-17 had given 0; Cr near 1 and tiny NTU lost figures); ntu_shell(0) is 0; erfc by its continued fraction from 1.5 (1 − erf had lost figures below 2.5); lmtd by ln_1p; nu_dittus's exponent compared within round-off; eff_cross marked approximate; the pack's fouling comment made clear.
- Checks: 114 engine tests, fuzz with heat functions, 126 UI tests.

### 2026-12-03: Session 1, continued (0.2.15)
- 0.2.14 released (the release dispatched with `gh api`, the GitHub tools having been retired).
- `electrical.rs` with fourteen functions (r_cu, r_al, vdrop3, vdrop1, q_pfc, z_tr, isc3, ipeak, s_min, symcomp, phases, l_line, c_line, n_sync); pack 35, short circuit at a switchboard (field Electrical): 250 MVA at 11 kV, 1000 kVA 6 % transformer, 2 × 240 mm² Cu over 30 m: Z_k 2.766 + 11.006j mΩ, I_k 21.37 kA, i_p 44.76 kA.
- The Engineering tab holds six groups (Properties, Dynamics, Flow, Heat, Electrical, Signals) and still fits at 960 px.
- Review (8 findings, formulas and pack confirmed against IEC 60909 and IEC 60228 to every digit): phasor sums divided by 3 before adding (overflow had given zeros); isc3 and ipeak refuse results too large; negative voltages, currents and lengths refused; vdrop takes pf 0 and a negative pf for a leading load; s_min's k is a plain number (√s cannot be a unit); the pack's cable check now uses a fault at the start of one cable (I_kT 24.37 kA, not half the board's) by its thermal equivalent current I_th (IEC 60909 §12): 79.9 mm², not 33.4. Left as they are: q_pfc shows in W like any power (a function cannot choose its display unit), and a sheet's own function named like a module's draws its call upright (latex has no sheet to look in).
- Resistivities named for their sources, IEC 60028 and IEC 60889 (IEC 60228 tabulates maxima per size).
- Checks: 117 engine tests, fuzz with electrical functions, 127 UI tests.

### 2026-12-03: Session 1, continued (0.2.16)
- The user asked for 0.2.16 while 0.2.15's review ran: 0.2.15's fixes were finished and pushed first (its draft for 0.2.16 kept out of that commit), then 0.2.16 built.
- `mechanical.rs` with fourteen functions (vonmises, tresca, principal, goodman, gerber, soderberg, buckling, lame_hoop, lame_radial, press_fit, l10_ball, l10_roller, lewis_Y, lewis); pack 36, shaft fatigue and bearing life (field Mechanical): 40 mm shaft, 300 N·m reversed, 400 N·m steady, machined steel 690/580 MPa: n_f 2.24, n_y 5.25; bearing C 30.7 kN at 2.5 kN, 1450 rpm: 21 290 h.
- The Engineering tab holds seven groups and still fits at 960 px.
- Review (1 defect, 4 small; every formula and table confirmed): Gerber's root written 2/(q + √(q² + 4r)) (the other form gave 0 for a mean stress of 1 Pa); von Mises scaled before squaring; Lewis takes whole teeth from 12, beyond 400 towards the rack's 0.485; a message reworded; the calc packs' help card brought up to date (Control field, packs 28–36).
- Checks: 120 engine tests, fuzz with mechanical functions, 128 UI tests.

### 2026-12-03: Session 1, continued (0.2.17)
- 0.2.16 released after its review fixes.
- `hvac.rs` with ten functions (psy_pws, psy_w, psy_rh, psy_dew, psy_wb, psy_h, psy_v, psy_rho, psy_t, deq_rect); pack 37, air-handling unit cooling coil (field HVAC): 30 % outdoor air at 33 °C/45 % with return at 24 °C/50 %, coil to 13 °C/95 %, 2.5 m³/s: 57.2 kW, SHR 74.6 %.
- The engineering modules agreed on 18 Nov are complete (0.2.11–0.2.17); next on the roadmap is 1.0 (validation report, user guide, signed installer). The Engineering tab holds eight groups and still fits at 960 px.
- Review (7 findings, formulas and pack confirmed): the pack's dehumidifying check compared the leaving air with the room's, so negative condensate could pass: now m_w ≥ 0 and the supply's dew point under the room's; psy_wb works above the boiling point at p; near 0 °C the wet bulb has a root on each branch (eq. 35 ends above eq. 33's start): the ice root is taken first; bisections stop at the last figure (80 at most, from 200); psy_rh refuses W above saturation; no hidden cap of 10 on W; the docs name the functions that take p; the UI test count was 130.
- Checks: 123 engine tests, fuzz with HVAC functions, 130 UI tests.

### 2026-12-04: Session 1, continued (0.2.18)
- 0.2.17 released (the release run's install check failed once attaching to the window, passed on the one re-run; it had passed in CI on the same commit). The user wanted more before 1.0: Calc was compared in conversation only with other calc and mathematics tools (FAMILY §13: no names in any file) and the agreed list is numeric gaps first: calculus, optimisation, splines and eigenvalues, statistics, parameter studies, contour plots, spreadsheet files, locked regions; a full computer algebra system is not a goal.
- `calculus.rs`: integral, derivative, polyroots; the Math tab gains a Calculus group. The clash of sheet names with unit symbols (met four times while testing the modules) is warned on the line, with brackets as the way to write the unit.
- Review (12 findings; the rules, the binding and all 37 packs, SI and US, unchanged to the byte): derivatives from seven first steps (a tenth of the point's size, of 10 for a temperature, then by tens), the best kept, settled against the result or the function's size (the single 10 % step had failed sin(x) at 100 and water at 20 °C); integrals also settle against ∫|f| and read as 0 below its round-off (a whole period had failed); nested work shares a budget of two million evaluations; equal limits keep the integrand's units; a sum as the integrand drawn in brackets; messages give the point in °C for a temperature and powers of ten when large; the clash warning looks through 2*998 kg and −998 kg, leaves out the line's own parameters and products typed with spaces, and a bracket that starts with a name of the sheet's (1.5 (m*g)) says it reads the unit; a display warning is added to it, not put in its place; the help says functions called inside an integral see its variable.
- Checks: 127 engine tests, fuzz with calculus, 131 UI tests.

### 2026-12-05: Session 1, continued (0.2.19)
- 0.2.18 released. `optim.rs` and `Stmt::Optimize`: minimize/maximize f for x in a .. b, or for x = guess, … with constraints; the Calculus group gains min and max keys; help, glossary; pack 38 (least-mass box beam, against SLSQP from four starts). A value that rounds to 1 of a unit now takes that unit (0.99999 m was 1000 mm).
- Review (12 findings, all but the documented limits fixed): bilinear and cubic objectives gave a false "no greatest value" or a wrong optimum (the first penalty too weak: now raised from the last good point); the stop ignored complementarity once multipliers were updated (now |max(c, −λ/μ)|); constraints with both sides zero at the guess were scaled by 1 SI unit (now by their change too); checks of zero-sided, strict and equality constraints failed by round-off (margin, strict snap, projection); zero guesses gave few figures (unit scale, rescaled passes, gradient test relative to the variables); the snap could discard a small optimum (window 1e-6, 1e-14); degenerate feasible sets and poles are reported; Brent's tolerance near zero; the wording for finding a target value no longer borrows a spreadsheet feature's name.
- Checks: 132 engine tests, fuzz with minimize/maximize, 131 UI tests.

### 2026-12-07: Session 1, continued (0.2.20)
- A user's sheet failed with "A power must be a plain number": a table's columns are vectors even with one row, so an exponent worked out from them is a one-entry vector, and `^` took only a single number. A plain-number vector of powers now works entry by entry (as `*` and `/` do); on a base with units every entry's power must be the same, so the result keeps one unit, with a clear message otherwise; a power with units names its units. Test `powers_from_a_table_work_entry_by_entry` uses generic values. Review (4 findings, all fixed): an angle base went entry by entry on complex values but was refused on real ones (both now drop the angle and work entry by entry); equal powers were compared exactly (now to 1e-9, as pow_dim); a blank cell in the powers gave the units message (now "blank or not a number"); an empty vector of powers lost the base's units (now refused). Shipped alone as 0.2.20 at the user's request; splines, 2-D interpolation and eigenvalues move to 0.2.21.
- Decision: user reports and screenshots from companies stay private: no names, data or images in the repo, tests, commits or notes; reproduce with generic values.

### 2026-12-07: Session 1, continued (0.2.21 hardening, step 1: inputs of every kind)
- Probes (kept out of the repo): every pack with each plain input as a one-entry and a two-entry vector; every function and operator with a working call, then each argument as a one- and two-entry vector; every function with random extreme arguments (53 700 calls: no panic, no hang, no NaN shown).
- Found and fixed: a one-entry vector was refused wherever one value is needed (checks, conditions, ranges, solve, minimize, ODE starts, fit guesses, transfer functions, plots, isc3, ipeak, thd, filters, integral limits, derivative points: 25 guards), and did not go with a longer vector ("different lengths (1 and 1000)"); `Val::many()` (more than one value) replaces `vec` in those guards, `zip`, `count`, `at` and the element-by-element helpers of propfn, pipeflow, heat, electrical, mechanical and hvac; `Val::one()` drops the brackets of a starting value, guess or checked value. A failed line whose name is a constant's (i, j, e, g) silently became the constant (a failed g = … gave 9.81 m/s² below it); now "has an error on its own line", and a failed name used as a function says so too (built-in functions stay callable). Blank table cells were skipped by max/min and read as false by comparisons, checks and if; now refused where used ("blank (an empty table cell) or not a number"), len/rows/cols still count them. Complex entries in a vector literal ([(8 + 6j) Ω, 2 Ω]). Wording: "the point is is", "the limits are each is", "1 values".
- Kept as tests: `packs_work_with_one_row_inputs`, `one_row_columns_and_blank_cells`, hardening `every_function_with_extreme_arguments_never_panics`.
- A table whose formula row holds a single value (0.831, 35.71 + 273.15: values typed in the wrong row, from a user's report) now says so, and that the table has no rows yet.
- Step 3, accuracy (`tools/accuracy`, run by `examples/acc.rs`): 841 cases against mpmath, iapws (IF97 and IAPWS-95), CoolProp, scipy and numpy, and formulas written again from their sources. All agree within tolerance except as listed in its README. Fixed: the dilute-gas fits of nitrogen and methane viscosity had drifted from the reference correlations (CH4 μ +2.4 % at 200 K); refitted (now within 0.5 %) and pinned by a test. Nitrogen conductivity was refitted too, then restored after the review: it follows Lemmon and Jacobsen (2004), 65.35 mW/(m·K) at 1000 K, and CoolProp's dilute term runs 6 % above it (air came out below both N2 and O2).
- Decision: a one-entry vector is one value wherever one value is needed, and goes with every entry of a longer vector, as a single number does; a blank cell is an error where it is used, never skipped.

- Pack 39, `compressor-datasheet` (centrifugal compressor data sheet laid out like API 617), at the user's request, made from the layout of a data sheet they shared privately: nothing from that document is in the repo, every value is generic. Two sections, one row per case: inlet volume and standard flow, polytropic n and head, discharge temperature, gas power; train power with the +4 % tolerance; the speed each case needs and its turndown from the vendor's 100 % curve, and head, efficiency and power maps by the fan laws with the surge line. Checked against a separate Python calculation (test `compressor_datasheet`).
- Found while building it, fixed: a plain number in a % or ppm table column ignored the column's unit (80 stayed 80, not 0.8; `has_unit` decides whether a cell carries its own); a table of formula columns only showed no rows (it now has a row per value of its first column); a linear plot axis labelled its end as 12,960.000000000002 (labels now to 6 significant figures). `examples/packs.rs` prints table columns too.
- Decision: a datasheet is a calc pack (a sheet with tables per section and case), not a new kind of region; free-text fields (service, tag) live in the title block, since table cells hold values only.

- 0.2.21 review (4 findings and 2 minor): N2 conductivity restored (above); the wrong-row warning no longer fires on a vector formula ([1, 2, 3], linspace); if over a vector takes a one-entry vector as one choice (it gave NaN past the first row) and refuses choices of another length; the plot axis ends are rounded to 12 figures instead of labels cut to 6 (which repeated close ticks). Left as is: pi in a % column counts as a name (314 %); a formula-only table whose first column is a single value has no rows. serde_json 1.0.157 for RUSTSEC-2026-0649.
- 0.2.21 released (installer and SHA256SUMS on the release). The first release run failed in the Windows install test: `tests_win/ui.cjs` connected over the debugging port before the window had a page (`pages[0]` undefined); it now waits up to 60 s for the page.
- 0.2.21 shipped at the user's request with steps 1 and 3, the formula-row hint and pack 39, so the % column and formula-only table fixes reach their datasheet; steps 4 to 6 move to 0.2.22 and the numeric tools to 0.2.23.

### 2026-12-07: Session 1, continued (0.2.22 hardening, step 4: crashes and freezes)
- Probe `examples/hang.rs` with `tools/limits/cases.txt` (about 70 cases: huge ranges, matrices, powers and units, nested integrals in plots and solves, stiff and long ODEs, big fits, FFTs, exact maths, loops, recursion, indexing). Most were already stopped by existing limits (ranges 100,000 values, identity 100, unit powers 60, matrix powers 64, loops 100,000 rounds and 1,000,000 per line, nesting 40, conv size, fit points, exact-maths term counts).
- Found and fixed: functions that each call the one below twice (2³⁰ calls, no loop) never finished; a loop of 100,000 rounds over a 100,000-value vector took 12 s; nested integrals in a plot took 8 s. Now: at most 5,000,000 calls of the sheet's own functions per line (`MAX_CALLS`), and time limits of 5 s per line and 20 s per sheet (`LINE_TIME`, `SHEET_TIME`; ten times longer in debug builds), checked every 1,024 evaluations; a stopped line says so, and past the sheet's limit the remaining lines say they were not worked out. `run_limited` takes other limits (tests). A panic in one line (a bug) now shows on that line, and the rest of the sheet works out (before, the whole sheet came back empty). A table of formula columns shows at most 2,000 rows, like a typed one (a long range would have drawn 100,000 rows). Messages: a 40-deep chain of different functions no longer says one "calls itself", and limit messages are not prefixed with "In f_30: In f_29: …".
- Decision: the calculation stays on the window's thread for now (Tauri runs sync commands there, in order); the time limits bound any wait. Moving it off the thread needs edits to stay in order, a step 5 question. Four nested derivatives take 4.7 s (step 5).

### 2026-12-08: Session 1, continued (0.2.22 hardening, step 5: speed)
- Measured with `examples/bench.rs`: the engine is fast (slowest pack 35 ms; all 39 packs in one 1,015-region sheet 80 ms). The wait was the window: every edit rebuilt every region from the new state (about 800 ms on the big sheet).
- Fixed: `setOut` keeps the region, result and variable objects that did not change (compared as JSON), so Solid redraws only those; the math view memoises its result. An edit on the big sheet now redraws in about 110 ms. A UI test checks that an edit redraws only what changed.
- The calculation now runs off the window's thread: `apply` and `history` are async commands; the sheet is changed and copied under the lock, and worked out after it is released. Edits, undo, redo, save, options and loading go through one queue in the window (`serial` in store.ts), so they stay in order; the status bar says "Working out…" after 300 ms.
- Undo keeps whole copies of the sheet: besides the step limit it now keeps at most 256 MB of copies (text and data sizes), never fewer than 10 steps (a sheet with 24 MB of pictures had cost 2.4 GB).
- Decision: compare by JSON in the window rather than send diffs from the engine: simpler, and it costs a few ms on the big sheet.

### 2026-12-08: Session 1, continued (0.2.22 hardening, step 6: error messages)
- Probe `examples/errs.rs` with `tools/errors/cases.txt` (about 250 wrong lines: syntax, names, units, numbers, functions, vectors, definitions, checks, solve, plot, programs, ODEs, fits, optimisation, property functions). Each message read for whether it marks the right place and says what to write instead.
- Fixed: a mistyped name or function now offers the one meant (Sin, PI, x1 for x_1, sinn, linterp: by capitals, underscores, or one letter in names of four letters or more), and an unknown function is named before its values are worked out (root(x^2 - 2, x) said x was not defined); a function defined further down says so. A mistyped unit offers the unit (kw → kW, Kg → kg, metres → m, inches → in); barg and psig say pressures are absolute and how to add the atmosphere; two units in a row (3 N m) say to join them with *. "3 m in mm" and "-> ft" point to the unit menu instead of "Unexpected text". A stray = says only a name goes on the left and offers solve; in a check it offers ==; h(1) = 2 says the brackets hold names; f(x, x) is refused. "from … to" in a range shows the form with in and "..". and, or and not say to multiply tests (a test is 1 when it holds). "1.2.3" says it has two decimal points (it said the number was too large). A negative number to a fractional power says so and offers cbrt (it said too large or not a number). A length to the power 0.5, or sqrt of a length, says to divide by a unit first. An unknown with a plain range or guess whose units then clash says to give it a unit. An ODE right side missing its 1/time says to divide by a time. "Out of range" names the vector. "a pure number" is now "a plain number", as in every other message.
- Kept as test `error_messages_say_what_to_do`.
- Decision: suggestions are offered only when close (same but for case and underscores, or one letter in four or more), so a short unknown name keeps the plain "define it above" message.

### 2026-12-08: Session 1, continued (0.2.22 released)
- Independent review of the release found and fixed: the release profile had `panic = "abort"`, so the per-line catch never caught anything in the installed app (removed: a bug in one line now shows on it instead of closing the window); with the calculation off the window, New, Open, a pack or a template right after an edit read the old "not dirty" state and replaced the sheet without asking (`keep` now waits for queued edits; the Save in "Save changes?" goes through the queue; UI test with a slow apply); a line that panicked could leave a function's parameter set for the lines below (the sheet is now worked out again with that line skipped); vectors of different lengths with a negative base gave the fractional-power message; kpag suggested "kPa" as typed (kpa); the undo budget ignored the title-block logo.
- Decision: release builds unwind on panic (a little larger, but a bug in one line must not close the window and lose work).

### 2026-12-11: Session 1, continued (0.2.23 UI)
- Studied Datum Plan's new UI and brought Calc in line: Plan's two-tone sprite recoloured to amber (a script maps Plan's blues to Calc's ambers), plus 33 icons of Calc's own in the same style; every command with a different meaning now has its own icon.
- File › Home in sections (New, Recent cards, packs with a drawn sheet picture, field chips and a search, Learn and plan); File bar with Import and Plan's height-fitting sizes.
- Ribbon: groups fold from the right into named buttons; collapse to the tabs with Ctrl+F1, a double-click or the arrow (a tab then peeks the ribbon over the sheet). Variables panel over the sheet under 1100 px; the page fits the width at 100 % or less; the plot's PNG button readable in the dark theme.
- New UI tests (Home filters and search, Import, a 600 × 520 window); before/after screenshots sent to the user before release.
- Independent review fixed: a folded group's button could not close it (Solid's delegated currentTarget is read later as document); the close listener now goes with the popup and a resize closes it; crossing 1100 px restores the Variables panel as the user left it on a wide window; the canvas keeps its scrollbar gutter so fitting the width cannot flip the scrollbar on and off.

### 2026-12-13: Session 1, continued (0.2.24 layout)
- The user found the window hard to work with: symbols and functions as rows of keys across the ribbon, variables on the right. A mockup (left bar, a white pane beside it, the sheet on the right) was approved; accessibility moves to 0.2.25 and the numeric tools to 0.2.26.
- New `ui/src/panes.tsx` with six panes; pane state in `store.ts` (kept per user, closed by default under 1100 px, Ctrl+B shows or hides the last one); the Variables panel on the right is gone. Ribbon: Math by named buttons, Engineering by field menus from `lists().groups`. `function_groups()` in the engine; `dump` writes `lists` into the UI test fixture. Menus close with Escape.
- UI tests rewritten for the panes and menus; before/after screenshots sent to the user before release.
- Independent review fixed: a symbol or statement clicked with a line only selected was appended to its end (now: back where the cursor was left in that line, else into an empty selected line, else a new line; statements always on a new line unless the line being edited is empty); a click while a table cell was edited made a stray line (now typed into the cell); the bar's buttons took focus from the line being edited; the arrow keys from a heading jumped to step 1; Enter on a heading edited it instead of folding; a pane that failed to draw could not be closed; the drag grip leaked its listeners after a cancelled drag; clicks typed one after another; step numbers skip empty text; the pane is at most 85 % of the window and Escape closes it on a narrow one.

### 2026-12-17: Session 1, continued (0.2.25 accessibility)
- Baseline axe run found missing names, roles, landmarks and headings, contrast below 4.5:1, an unlabelled table editor and unreadable page controls in the dark theme; all fixed, and axe now runs in the UI tests in both themes.
- Added: MathML, F6 between areas, keyboard menus, a dialog focus trap with focus restored, Steps as a tree, announcements of lines and toasts, Options › Text size, :focus-visible, forced colours and reduced motion.
- Independent review fixed: CSS zoom broke printing and placed menus wrongly (now the webview's zoom); F6 on the File page went to hidden areas; a chosen menu item left focus on the page body; Steps numbering counted headings and the arrows skipped them; Tell me neither kept nor gave back the focus; lines were announced on clicks; F6 did nothing while editing a line.
- Decision: text size by the webview's zoom, printed sheets unchanged.

### 2026-12-17: Session 1, continued (0.2.26 numeric tools)
- New `crates/core/src/numeric.rs`: spline, pchip, interp2, eig and eigvecs, with units; listed as Interpolation and eigenvalues in the Functions pane, and a Curves and Matrices group on the Math tab with a help card.
- Unit tests against reference values computed independently; the hardening test calls eig and eigvecs with random input.

### 2026-12-19: Session 1, continued (0.2.27)
- The user asked for 0.2.27 and a check of the whole app for commercial names. The audit found only the .docx standard named after an office suite, in two module comments and the changelog: now ISO/IEC 29500. The v0.2.10 release notes on GitHub still carry the old wording (this session may not edit releases), and one old commit message does too: history is not rewritten.
- New `crates/core/tests/public_words.rs`: every text file in the repository is checked for product names (as hashes), alone or as two or three words; the Windows registry path in the smoke test is the one exemption.
- Profiled a sheet of all packs (1015 regions) in the window: first draw 2.0 s → 1.1 s, 20 keys typed 590 ms → 125 ms, a redraw after an edit 120–150 ms → about 100 ms. The engine was already fast (91 ms for all 1015 regions).
- New `crates/core/src/stats.rs` and the `study` statement; references from mpmath (two remembered t values were wrong and were corrected from it).
- Review fixes: the incomplete beta no longer recurses (a one-ulp case overflowed the stack); comb refuses k > 1030 (it hung); the t distribution uses the normal expansion above ν = 10⁶ and logarithms for huge |t|; a study keeps a temperature's scale in its warning, gives the failing line's own reason, refuses a list input, shows conditions as true/false, leaves out a cell in other units; `study = 5` and `study(x) = …` stay names (`is_study`); the sheet is shared by Arc and lines that broke are passed over; the .docx export carries a study's table and each line's warning. Lock file: serde and pin-project-lite past yanked versions.

### 2026-12-25: Session 1, continued (0.2.28)
- A GitHub issue asked for m/s² and g "and all the kinematic units". Probing showed they already work (m/s^2, 2*g, km/h, mph, kn, rad/s, rpm, rad/s^2, rpm/s); the user answered the issue with how Calc writes them and closed it. Writing a power as a bare digit (m/s2) is not read: s2 can be a name on the sheet (s2 = 4 made 9.81 m/s2 a length), so ^ stays.
- 0.2.28: contour plots (`contour.rs`, `Stmt::Contour`, `ContourView`), the gn unit so an acceleration shows as so many g, and rad/s ÷ 2π in Hz. Review fixes: `levels` looped without end on a range too small to divide (x*5e-324) and drew noise for round-off-only values; only exactly 2π turns rad/s into Hz (ω/π stays rad/s); levels rounded to 12 figures. Found while checking the review: `<Show when={o().plot}>` without `keyed` kept the first chart after a recalculation (a plot drew its old curve until the sheet was reopened); plots and contours are now keyed, and a UI test edits a value above both.
- CI: the macOS job went unassigned twice (GitHub capacity) and never ran; the user chose to drop macOS from CI. The platforms job now runs on Windows only (Linux is the check job). Tests: levels and a circle's contour, the statement with units, blanks, errors and names; the grammar fuzz writes contours and checks the grid and lines.

### 2026-12-26: Session 1, continued (0.2.29)
- 0.2.28 released after the user dropped macOS from CI (two runs with no runner assigned).
- 0.2.29: sliders on inputs (`slider.rs`, `Op::Slider`, `Op::Slide`, `Doc::preview`, the `preview` command, `SliderView`, Insert › Slider, right-click › Slider, a range dialog). Review fixes: −5 °C made the slider vanish mid-drag (°C folds its minus into the number); tiny values were written as 0 and huge ones with 24 digits (e notation now); 75 % moved to 76 % at first touch (the default step is one the value is on); steps like 0.125 lost a decimal; a slider could go on a text region or on 1.5e308. Tests: unit tests, the Doc ops with preview and undo, the op fuzz, and a UI test that drags a slider (previews while moving, one apply on letting go).

## 5. Known limits and next steps

- Moist air uses ASHRAE's ideal-gas relations: humidity ratio and enthalpy about 0.5 % below the real-gas model (no enhancement factor). Methane cp at 1000 K is NASA's, which differs from JANAF by 2.5 %.

- Optimisation from guesses finds a local optimum, to about 8 figures (a bound with a zero multiplier to about 1e-7 of its scale); a nonsmooth objective or constraint (abs, max, floor) may stop short of it; a flat point (x³ at 0) stops it; a value that falls without limit toward the edge of where it can be worked out (ln x toward 0) stops at that edge instead of being reported; bounds beyond 1e12 times the guesses read as no least value. The display threshold for the next unit up (0.99995) ignores the digits setting.
- Energy and torque share a dimension: a force times a length (and a power over a speed) shows in N·m, a power times a time in J; m·g·h shows in N·m too (choose J in the unit menu).
- Complex values work in arithmetic, tables and sqrt, exp, ln, sin, cos, tan, sinh, cosh, tanh, abs, re, im, arg, conj, polar, par, db, sum and mean; checks, solve, plots and ranges take real values (plot db(H) and arg(H)). Results show j, also when i was typed.
- A frequency typed as 1/s, or worked out without π (P/T for a torque T typed in J), is read as cycles (Hz); write ω = 2*pi*f, or a speed in rpm or rad/s, where radians are meant.
- Two windows that crash together leave two copies; the newest is offered first, the other at the next start.
- Exact algebra: polynomials and fractions of them only (no sin, roots, logs); several symbols cancel only by common symbols and exact division; factor splits one-symbol polynomials by rational roots (x² + 1, x² − 2 stay whole) and takes common factors out of several-symbol ones.
- With View › Fractions, a result in a unit reads as a fraction of the unit shown (7/12 m in m, 1750/3 mm in mm); choose the unit for the nicer form.
- Material values are Atlas's typical ranges for generic grades (draft), not design values or a standard's minimums; fracture toughness is not offered (MPa·√m).
- Vectors are shown as their first values and the last; there are no matrices yet (0.3).
- Tables hold values and formula columns, not free spreadsheet formulas per cell.
- The installer is not code-signed (1.0).
