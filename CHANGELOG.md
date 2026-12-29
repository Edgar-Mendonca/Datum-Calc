# Changelog

## 0.3.7 — 2026-12-29

Datum Calc on the command line.

- dcalc.cmd, installed beside the program, checks sheets and exports them without opening the window, for batch files and automatic checks.
- `dcalc check pump.dcalc` works the sheet out and lists every check (PASS, FAIL or NOT WORKED OUT, with both sides and the ratio), the lines with errors, and the summary. It exits with 0 when every check passes and no line has an error, 1 when one does not, and 2 when a file cannot be read. Several sheets can be checked at once; `--quiet` prints the summaries alone. A damaged file's notes are printed.
- `dcalc export pump.dcalc pump.docx` writes the Word document (plots are drawn by the window, so it leaves them out); `dcalc export pump.dcalc pump.xlsx` (or .csv) writes each table and study.
- `dcalc help` and `dcalc --version`. A .dcalc file given on its own still opens in the window.
- The Windows install test runs dcalc.cmd on the installed program: a passing sheet, a failing one and an export.

## 0.3.6 — 2026-12-29

A tidier engine, step 3 of 3.

- How each region is worked out (a line's statement: assignments, checks, solve, optimisation, plots, studies, fits, differential equations, contour plots, the sheet's own units; programs, tables and materials) moved into a module of its own. The main evaluation file now holds only the sheet's names, the results and the run from top to bottom: 569 lines, from 3,104 in 0.3.3.
- Nothing changes in what Calc works out: every pack's full results, in SI and US units, are byte for byte the same as in 0.3.3.

## 0.3.5 — 2026-12-29

A tidier engine, step 2 of 3.

- The built-in functions and constants, and how a call is worked out (the sheet's own functions and programs first, then the built-in ones), moved into a module of their own. Nothing changes in what Calc works out: every pack's full results, in SI and US units, are byte for byte the same as in 0.3.3.

## 0.3.4 — 2026-12-29

A tidier engine, step 1 of 3.

- Values, their arithmetic (real and complex numbers, vectors and matrices, angular frequencies, gauge pressures) and how they are written moved out of the main evaluation file into a module of their own. Nothing changes in what Calc works out: every pack's full results, in SI and US units, are byte for byte the same as in 0.3.3.

## 0.3.3 — 2026-12-29

Material values say what they are.

- Under every material, in the warning colour with its sign, one wording says what its values are: typical values for a generic grade (the middle, low or high end of each range), from published ranges, and not design values, a standard's minimum values or a certificate's values. The sheet, print, the .docx and the web page show the same words.
- Names worked out from a material's values are followed down the sheet: through other lines, functions, solves, programs and table columns. A check that rests on them says which materials it uses and asks for the values to be confirmed against the governing standard or the supplier's certificate. A name set again from other values stops carrying the note.
- The web page export shows a line's warning.

## 0.3.2 — 2026-12-29

The pressure-vessel pack in the corroded condition.

- The required shell thickness by UG-27(c)(1) now takes the inside radius in the corroded condition (grown by the corrosion allowance), as the code does; the hoop and longitudinal stresses use the corroded diameter too. For the pack's example the thickness goes from 9.232 mm to 9.251 mm and the hoop stress from 85.71 MPa to 85.93 MPa.
- Two new checks give the limits of that formula: the thickness at most half the inside radius, and the pressure at most 0.385 S E.

## 0.3.1 — 2026-12-28

Gauge and absolute pressures, actual and standard volumes.

- Gauge pressures in barg, kPag, MPag and psig. A gauge pressure stays gauge: gauge minus gauge is a difference, gauge plus or minus a difference is gauge, and gauge pressures compare with gauge pressures. It is shown in a gauge unit only, and a plain pressure never in one.
- to_abs(p, p_atm) adds the atmosphere you give it; to_gauge(p, p_atm) takes it away.
- A gauge pressure in a product, a ratio, a power or a property function (a gas law, a pressure ratio, steam properties), or mixed with an absolute pressure, is an error that says how to convert. Write p − 0 barg for the pressure over the atmosphere, as in a wall stress.
- Standard volumes of gas count the gas, in moles of ideal gas at their reference conditions: Nm3 (0 °C, 101.325 kPa), Sm3 (15 °C, 101.325 kPa), scf and MMscf (60 °F, 14.696 psia), and the flows MMSCFD and SCFM. 1200 Nm3/h times a molar mass is a mass flow. Adding a standard volume to an actual one is an error that names the conversion (V = n Z R T/p at the actual pressure and temperature).
- A table column in barg holds gauge pressures; a cell in bar among them is an error.
- A plain pressure the size of the atmosphere added to a gauge pressure (3 barg + 1 atm, the old way of making it absolute) leaves it gauge, and the line says so and points to to_abs.
- A preferred pressure unit stands for both kinds: with barg preferred, a gauge pressure shows in barg and an absolute one in bar. The unit menu offers only units of the value's kind.
- Older sheets work as before. barg was not a unit until now, and a sheet that defined psig or MMSCFD itself keeps its own definition, with a note.
- The compressor data-sheet pack types its pressures in barg, makes them absolute with to_abs, and gives its standard flow in the built-in MMSCFD (at 60 °F, where it used 15 °C before: 52.467 MMSCFD for case 1, from 52.366).
- A yanked Linux-only dependency was updated.

## 0.3.0 — 2026-12-28

How each solve and optimisation ended.

- Under every solve, minimize and maximize, a line says how it ended: converged, and how closely the two sides of the equation (or each equation of a system) agree, against their size; after how many evaluations or Newton steps; and by which method.
- A least or greatest value over a range is said to be over the whole range (a scan of 201 points, then Brent's method), with the one way it can miss: a dip narrower than a 200th of the range. One from guesses is said to be local, near the guesses, with how closely its constraints are met: other guesses may find a better one.
- A root where the equation only touches zero says so.
- Failures keep their own messages: no solution from these guesses, no root (a pole or a jump), constraints that cannot all be met, a value without limit, a search that does not settle.
- The line is shown on the sheet, in print, and in the .docx and web page exports.

## 0.2.35 — 2026-12-28

Every pack's scope and limits. This release also brings the changes of 0.2.34 below, whose own release stopped before anything was published (a check of the installer could not reach GitHub).

- Each of the 39 calc packs opens with a Scope and limits block: what it works out and under which assumptions, what it does not cover that an engineer might assume it does, and the basis of its formulas (the standards and textbooks it already cites).
- Packs that are simplified versions of what a standard or a vendor governs (pipe wall, pressure vessel, short circuit, orifice metering, compressor sizing and data sheet, welds, flanges, bolts, beams, columns, box beam, voltage drop, thermal expansion, harmonics) say they are preliminary calculations: they do not show compliance with a standard or a vendor's guarantee. Their cards in File › New are marked Preliminary, and every card shows its scope when pointed at.
- Format › Region Style › Scope and Limits gives any text region the same framed block, printed and exported (.docx and web page) as it shows.
- A test keeps every pack's block in place and complete.

## 0.2.34 — 2026-12-28 (published in 0.2.35)

Data safety: nothing lost or overwritten without a word.

**Files**
- A file that cannot be read exactly as saved (a damaged region, a value of the wrong kind, text or a table over the limits, bytes that are not text) opens as an unsaved copy, with a list of what was lost or changed. The original file is not changed; save the copy under a new name once checked. Before, such a file opened as if nothing had happened.
- Saving writes a file of its own next to the sheet, flushes it to the disk and then puts it in place in one step. If the file was changed since it was opened (by another window or program), or the sheet was recovered, Datum Calc asks before writing over it: Save Anyway, or Save As to keep both.

**Tables from files**
- A table read from a workbook or a CSV file keeps where it came from: the file, and for a workbook the sheet and the cells read. It is shown under the table, in print and in the exports.
- Cells that held formulas in the workbook are counted and the table warns: their values are those last saved there, not worked out again.
- A workbook with values on several sheets asks which sheet to read.

**Checks**
- The independent accuracy checks (against scipy, mpmath, the iapws and CoolProp libraries and formulas from their sources) run on every build and fail it on any unexpected difference, missing case or crash. Differences between models that were looked into are listed with their reasons; each run keeps a file of every case's result.

## 0.2.33 — 2026-12-28

Integrity: no silent wrong results. An independent review of 0.2.32 found four ways a result could be wrong without a word; each is fixed and tested.

**Fixed**
- Frequencies and angular speeds: a frequency in Hz counts cycles and an angular speed radians (rad/s, rpm, 2πf). Added, subtracted, compared, solved for, put in a range or in max and min together, both are now taken in cycles, one turn being 2π rad. Before, check 100 Hz <= 1000 rpm passed: 1000 rpm is 16.67 Hz. A value that comes out in plain 1/s, such as √(k/m) or v/r, may count radians, so it is left as it is, and a check of it against rpm says the 1/s is taken as rad/s.
- A line with an error no longer leaves an earlier value of its name in use. Lines that use it fail too and say which line to fix ("stress has an error on its own line (line 2)"); a later line that defines it again gives it a value again. This also applies to a solve, a table column or a program that fails, and to the lines a study works out again.
- solve: a change of sign counts as a root only where the equation passes through zero. A pole (1/(x − c)) or a jump is reported as one, not given as a root; every change of sign in the range is tried. A root where the equation only touches zero, as (x − c)² does, is now found, with a note that it is a double root; an equation whose least value stays above zero, such as (x − 1)² + 0.01, has no root.
- The summary of checks is worked out once by the engine and is the same in the window, the status bar, the print, the web page and the .docx. It counts every check: those hidden in print (listed, marked hidden) and those that could not be worked out (listed with the reason), and the lines with errors. It can no longer say all checks pass when one is hidden or failed to work out.
- A workbook (.xlsx) part whose size or checksum does not match its directory is refused as damaged.

**Checks**
- 24 values of nine packs (pump power, NPSH, heat exchanger LMTD, beams, pipe pressure drop, pipe wall, pressure vessel, compressor) against values worked out independently from the same inputs, at full precision.
- Tests for each of the four fixes, for the summary in print and the .docx, and for damaged workbook parts.

## 0.2.32 — 2026-12-26

Preferred units, and gravity shown as g.

**Preferred units**
- Units › Preferred Units: for each kind of quantity, the unit results are shown in when they have none of their own, such as bar for pressures, L/s for flows or g for accelerations. They apply to results, tables, studies, plots and contours, in SI and US sheets alike.
- A result's own unit (its ▾ menu) still wins, and a number typed with a unit keeps it. Only how results are shown changes, never what is worked out, so a sheet calculates the same on every computer.
- Saved with the sheet. Use for New Sheets makes them the start of every new sheet.

**Gravity**
- Accelerations in standard gravity are shown as g: 29.42 m/s² can be shown as 3 g from its unit menu, and a = 3 gn reads 3 g.
- Typing is unchanged: g alone is gravity (m*g), 3 g after a number is 3 grams, and 3 gn is an acceleration of 3 g.

## 0.2.31 — 2026-12-26

Locked regions.

- Lock a region (right-click › Lock, or Format › Lock) and it cannot be changed by accident: its text, unit, kind and style stay as they are, and it cannot be moved or deleted. It is still worked out, so its results follow the lines above it. A lock shows at its right.
- Check › Lock All locks every region once a calculation is checked; Unlock All opens them again.
- Double-clicking a locked region, or typing into it, says it is locked; a slider on a locked line is greyed out.
- The lock is kept in the file (a version before 0.2.31 opens the file unlocked). It guards against slips, not against changes on purpose: anyone can unlock a region. A sheet started from a template starts unlocked.

## 0.2.30 — 2026-12-26

Spreadsheet files.

- Insert › From File reads a table from a workbook (.xlsx, its first sheet with values) as well as a CSV or text file: a heading row such as Q (m3/h) or H [m] gives each column its name and unit, and a title written above the table becomes its caption.
- Export ▾ under a table, or under a study's results, saves it as a workbook (.xlsx) or a CSV file: each column headed with its name and unit, the values at full precision (not rounded as shown), the headings frozen in a workbook.
- Files are checked as they are read: a damaged or oversized workbook is refused with a message, never a crash.

## 0.2.29 — 2026-12-26

Sliders on inputs.

- A slider on an input line, such as Q = 120 m^3/h: drag it and the whole sheet is worked out again as it moves, results, checks and plots with it. Letting go writes the number on the line, as if typed, and is one step to undo.
- Insert › Slider or right-click › Slider on a line that sets a number. It starts from zero to twice the value, with a round step the value is on; the ruler button beside it sets the least and greatest values and the step, in the line's unit. Arrow keys move it too.
- Temperatures in °C and °F slide across zero; very large and very small values are written in e notation (1.5e-15 m).
- A slider shows on the screen only: print and exports show the line with its number. A line changed so it no longer sets a number keeps the slider's settings and says so.

## 0.2.28 — 2026-12-25

Contour plots, and two small things from a user's question about accelerations.

**Contour plots**
- contour eta(Q, H) for Q in 50 m^3/h .. 150 m^3/h, H in 10 m .. 40 m colours a value over two inputs, from light (least) to dark (greatest), with lines at round levels and a colour bar, each axis in the unit of its range and the value in its own.
- Under the plot: the least and greatest values and where they are. Point at the plot to read the value there; PNG saves it.
- Points where the value cannot be worked out are left blank, and the line says how many and why.
- Insert › Contour, the Functions pane and the help list it; the .docx and web page exports carry the plot.

**Units**
- gn, standard gravity, as a unit: a = 3 gn, and any acceleration can be shown in gn from its unit menu. g alone is still standard gravity (2*g), and g after a number still the gram.
- An angular speed in rad/s or rpm divided by 2π now reads in Hz: w = 3 rad/s, f = w/(2*pi) gives 0.4775 Hz.

**Fixed**
- A plot drew its old curve after a value above it changed, until the sheet was opened again: plots now draw again whenever their values change.

**Checks**
- The automatic checks build and test on Windows and Linux; macOS was taken out of them.

## 0.2.27 — 2026-12-19

Statistics, parameter studies, and a faster window for long sheets.

**Statistics with units**
- median(x), var(x) (in the units squared), quantile(x, 0.95) (or 95 %), sort(x) and corr(x, y), beside the mean, std, min and max already there. A spread of temperatures in °C is in K².
- The normal distribution: normcdf(x, μ, σ), the probability below x; norminv(p, μ, σ), the value with p below it; normpdf.
- The Student t distribution: tcdf(t, ν) and tinv(p, ν), for confidence intervals: mean(x) + tinv(0.975, len(x) − 1)*std(x)/sqrt(len(x)).
- gamma(x), lgamma(x), fact(n) and comb(n, k).

**Parameter studies**
- study P, P/Q for Q in 60 m^3/h .. 160 m^3/h works the lines above out again for each value of Q and shows the results in a table, each in its own unit: 11 values across a range, values by a step (for Q in 50, 75 .. 150 m^3/h), or given values (for Q in [60, 90, 120] m^3/h). The input is one written as Q = … above; the lines above keep their own values.
- A value that fails on one row shows a dash, and the line says where and why (the line above that failed, with its own reason). A condition shows true or false.
- A name study (study = 5, or a function study(x)) still works as before.
- Math › Statistics: Median, Normal and Parameter Study; the Functions pane lists the functions and the statement, with a help card.

**Faster with long sheets**
- Typing in a line of a long sheet is about five times faster, and a sheet of a thousand lines opens in about half the time: lines off the screen are not laid out until they come near it, plots are drawn together once the page is built, and a line being edited grows without measuring the whole page.

**Checks**
- Statistics against reference values to 13 figures and more; studies in their own tests and in the grammar fuzz.
- A repository test fails on the name of a commercial product in any file.
- The .docx export is described by its standard (ISO/IEC 29500), and now carries a study's table and each line's warning.
- Dependencies updated past releases withdrawn by their authors.

## 0.2.26 — 2026-12-17

Curves, grids and eigenvalues, with units.

**Curves through measured points**
- spline(x, xs, ys): a smooth curve through the points (a natural cubic spline), straight beyond the ends. spline(75 m^3/h, Q, H) reads a pump's head between the points of its curve.
- pchip(x, xs, ys): a smooth curve that keeps the points' shape: it never overshoots between them, so a falling curve keeps falling.
- Both take a vector of x values too, so one line gives a whole curve to plot.

**Values from a grid**
- interp2(x, y, xs, ys, Z): a value from a table over two quantities, such as an efficiency map over flow and speed, by straight lines in both directions. Z has a row for each value of ys and a column for each value of xs.

**Eigenvalues and eigenvectors**
- eig(A): the eigenvalues of a square matrix, smallest first; complex ones as a ± bj.
- eig(K, M) for a stiffness and a mass matrix (K·v = λ·M·v): sqrt(eig(K, M)) gives the natural frequencies in rad/s.
- eigvecs(A) and eigvecs(K, M): the eigenvectors as columns, in the order of eig, each scaled so its largest value is 1 (mode shapes).
- Symmetric matrices by Jacobi's method, others by the QR algorithm, up to 100 × 100.
- A repeated eigenvalue gets independent vectors; a matrix without a full set of eigenvectors is told so, not given copies.
- Looked-up values keep their meaning: a speed in rpm or rad/s among points in Hz is converted, a temperature difference among temperatures is refused.

**Where to find them**
- Math › Curves and Matrices: Spline, Grid Value and Eigenvalues; the Functions pane has them under Interpolation and eigenvalues, with a help card.

**Checks**
- Unit tests against reference values: spline and pchip, symmetric and general matrices, two masses on springs, a damped oscillator, complex pairs and random matrices.

## 0.2.25 — 2026-12-17

Calc for everyone: with a screen reader, from the keyboard alone, larger or in high contrast.

**Screen readers**
- Maths is read aloud: every equation and result carries MathML beside its drawing.
- Every button, field, pane, menu and dialog has a name and a role; the panes and dialogs have headings, and the window has landmarks (title bar, ribbon, left bar, pane, sheet, status bar).
- Moving to a line with the keyboard reads it out: "Line 4: P = ρ g Q H / η, equals 9.81 kW", or a check's pass or fail with the utilisation, or its error. Messages at the foot of the window are read out too, and the counts of failed checks and errors.

**The keyboard**
- F6 and Shift+F6 move between the window's areas: the title bar, the ribbon tabs, the ribbon, the left bar, the pane, the sheet and the status bar (on the File page, between its list and the page).
- Menus work with the arrows, Home, End, → into a submenu and ← back, Escape and Tab; focus goes back where it was. Dialogs and Tell me keep the focus inside while open and give it back when they close.
- Steps is a tree: the arrows reach the headings too, Enter or ← and → fold them.
- A clear focus ring on whatever has the keyboard.

**Seeing it**
- File › Options › Text size: 100, 112, 125 or 150 % for the whole window; printed sheets keep their size.
- Colours meet the contrast guidelines, in both themes; the page stays white paper with dark text in the dark theme.
- High-contrast modes are followed, and a request for reduced motion stops the animations.

**Checks**
- The UI tests run an automated accessibility check on every page, pane, tab, menu and dialog in both themes, and try F6, the menus, Tell me, the dialogs, the announcements and the text size from the keyboard.

## 0.2.24 — 2026-12-13

Easier to work with: everything you write with is in a pane at the left, and the ribbon has named buttons instead of rows of keys.

**The left bar and its panes**
- A bar at the left opens one pane beside the sheet: Steps, Variables, Checks, Symbols, Functions or Units. Click the open one again to close it, or press Ctrl+B to show or hide the pane; drag its edge to make it wider. It opens as you left it.
- Steps lists the calculation in order, numbered under its headings, each line with its result and unit, its check with PASS or FAIL and the utilisation, or ⚠ for a line with an error; inputs are marked. A click goes to the line, a double-click edits it, the arrow keys move from step to step, and a search finds a step or a name.
- Variables lists every name with its value and unit and the step that defines it; a click shows where it is defined and used, and goes there.
- Checks lists every check, failures first, and the lines with errors; the Checks button counts the failures and errors.
- Symbols has the operators, Greek letters, complex numbers, calculus and the constants; Functions has every function by field with what it gives, and the statements (check, solve, minimize, ode, fit, plot), found by a search; Units has the common units and every unit by kind. A click types it into the line or table cell being edited, or back into the selected line where you left the cursor, with the cursor where the next value goes; a whole statement such as check or solve starts a new line below. The panes and their bar keep the line you are editing open.

**A tidy ribbon**
- The rows of symbol and function keys move into the panes. The Math tab has Integral, Derivative, Polynomial Roots, Minimize, Maximize, Fit to Data, Simplify, Expand and Factor by name; the Engineering tab has a menu per field (Properties, Flow, Heat, Electrical, Mechanical, HVAC, Signals, Dynamics) listing what each function gives.
- Menus close with Escape.
- Under 1100 px wide the pane opens over the sheet.

**Checks**
- UI tests for every pane: Steps, a click and the arrow keys, the search, Variables and where a name is used, Checks with its count, Symbols and Functions typing into a line with the cursor in place, and the field menus.

## 0.2.23 — 2026-12-11

A new look, in line with the family's other apps, and a window that fits small screens.

**Icons**
- New two-tone icons: an outline with a light fill that means something (amber for sheets and maths, green for checks and updates, red for delete), darker fills in the dark theme and white on the File page bar.
- One icon per meaning: Copy Result, Duplicate, Insert Above, SI and US units, From CSV, Heading, Reference, Input, Numbers, each region style, Hide in Print, Fold Section, Getting Started, Glossary, Save As and Roadmap now each have their own; Updates no longer looks like Import.

**File page**
- Home in sections: New (Blank Sheet, Open, Import a table, Getting Started), Recent as cards, every calc pack with a small picture of its sheet, filtered by field or found by a search, and your templates and the roadmap.
- The bar on the left gains Import (a table from a CSV or text file) and fits any window height, so Options and Updates are always in view.

**Small windows**
- The ribbon never scrolls sideways: on a narrow window whole groups fold from the right into a button with the group's name that opens its commands, named.
- The ribbon collapses to its tab names with Ctrl+F1, a double-click on a tab or the arrow at the right; a tab then shows it over the sheet until a command is clicked. It stays collapsed next time.
- Under 1100 px wide the Variables panel opens over the sheet (View › Variables) instead of taking its width, and at 100 % or less the page shrinks to the window's width.
- The PNG button on plots is readable in the dark theme.

**Checks**
- 145 UI tests (new: the Home filters and search, Import on the File bar, and a 600 × 520 window: the File bar fits, the ribbon folds and collapses, the page fits).

## 0.2.22 — 2026-12-08

Hardening: no freezes, a faster window on large sheets, and error messages that say what to write.

**Freezes and crashes**
- A line that would take too long now stops after 5 seconds and says so, and the lines below still work out; a whole sheet stops after 20 seconds. A line also stops after 5 million calls of the sheet's own functions (functions that each call the one below twice never finished).
- A fault inside one line (a bug) shows on that line and the rest of the sheet still works out, in the installed app too; before, it closed the window.
- A table of formula columns shows at most 2,000 rows, like a typed one.

**Speed**
- The calculation runs off the window, so the window stays responsive while a sheet works out; edits, undo, redo and save stay in order, New or Open right after an edit still asks to save it, and the status bar says "Working out…" when it takes a moment.
- After an edit the window redraws only what changed: on a sheet of 1,000 regions an edit now takes about a tenth of a second instead of nearly one.
- Undo keeps at most 256 MB of earlier versions (and at least 10 steps), so sheets with large pictures or a large title-block logo no longer use gigabytes of memory.

**Error messages**
- A mistyped name, function or unit offers the one meant: Sin → sin, PI → pi, x1 → x_1, linterp → interp, kw → kW, Kg → kg, metres → m.
- barg and psig explain that pressures are absolute and how to add the atmosphere; 3 N m says to join units with *.
- "3 m in mm" and "5 m -> ft" point to the result's unit menu; a stray = offers solve, or == in a check; f(1) = 2 says the brackets hold names; and, or and not say to multiply tests.
- An unknown function is named instead of its first value; a function defined further down says so.
- 1.2.3 says it has two decimal points, and a negative number to a fractional power says so and offers cbrt (both said the number was too large).
- A root of a length says to divide by a unit first; a solve or minimize unknown with a range or guess without units, and an ODE right side missing its 1/time, say what to add; "out of range" names the vector.

**Checks**
- New probes for limits and error messages (tools/limits, tools/errors); 141 engine tests and 133 UI tests.

## 0.2.21 — 2026-12-07

Hardening and a compressor data sheet.

**Packs**
- Centrifugal compressor data sheet (39), laid out like the API 617 data sheet: two sections, one row per case. From the process data it works out the inlet volume and standard flow (MMSCFD), polytropic exponent and head, discharge temperature and gas power of each section, and the train power with the +4 % tolerance. From the vendor's 100 % speed curve it gives the speed and turndown of each case and draws the head, efficiency and power maps at 70 % to 105 % speed by the fan laws, with the surge line. A gas analysis gives the molecular weight.

**Fixed**
- A one-row table column (a one-entry vector) now works wherever one value is needed: checks, conditions, ranges, solve, minimize, ODE starting values, fit guesses, transfer functions, plots, integral limits and derivative points, and the electrical and signal functions. It also goes with a longer vector, as a single number does.
- A line that fails and whose name is also a constant (g, e, i, j) no longer leaves the constant in its place below: the lines that use it say it has an error on its own line.
- A blank table cell is an error where it is used, instead of being skipped by max and min or read as false by checks and if.
- A table whose formula row holds a plain value (0.831, 35.71 + 273.15) says it was typed in the wrong row and fills every row.
- A plain number in a % or ppm column takes the column's unit: 80 in a % column is 0.8.
- A table of formula columns only shows a row for each value it works out.
- Complex values can be entries of a vector: [(8 + 6j) Ω, 2 Ω].
- Nitrogen and methane viscosity at the ends of their ranges (up to 2.4 % off) now follow their reference correlations within 0.5 %.
- if over a vector with a one-entry vector as a choice gives that value in every row, not blanks; choices of the wrong length are refused.
- A plot's x axis labels its ends without round-off digits (12 960, not 12,960.000000000002).
- Wording of a few messages.
- The JSON library is updated to 1.0.157 for a security advisory (RUSTSEC-2026-0649).

**Checks**
- 53 700 calls of every function with extreme arguments: no crash, no hang, no hidden NaN; every pack with its inputs as one-entry vectors gives the same results.
- 841 results against independent references (mpmath, IAPWS-IF97 and IAPWS-95, CoolProp, scipy, numpy and formulas from their sources), in tools/accuracy. 137 engine tests and 131 UI tests.

## 0.2.20 — 2026-12-07

A fix for powers worked out from a table.

**Fixed**
- A power worked out from a table's columns now works. A table's columns are vectors even with one row, so (p2/p1)^((n - 1)/n) had a one-entry vector as its power, and ^ refused it with "A power must be a plain number". A vector of plain-number powers now works entry by entry, as * and / do; on a value with units every entry must be the same power, so the result keeps one unit; a power with units says which units it has.

## 0.2.19 — 2026-12-05

Optimisation: the least or greatest value of an expression, over a range or from starting guesses with constraints.

**Optimisation**
- minimize f for x in a .. b (and maximize): the least value over a range, from 200 points and then Brent's method near the best, so it is the least over the whole range unless a dip narrower than a 200th of it hides between points; a least value at an end of the range is warned, and a pole (a value falling without limit) is reported.
- minimize f for x = 1 m, y = 2 m with g <= 10 kN, h = 2 m: several variables from starting guesses, with constraints (<=, >=, =) in units; a local optimum by an augmented Lagrangian with quasi-Newton steps and a projection onto the limits that hold, to about 8 figures for a smooth problem. The line defines each variable at the optimum, shows the least value and names the constraints that hold it; inequalities are kept just inside their limits and equalities met to round-off, so checks of them pass, and a variable at a bound of zero is exactly zero.
- An objective that falls without limit, constraints that cannot be met or that leave no room, and units that do not match are reported on the line; integrals inside share one budget of work.
- For the input that gives a target value, solve is the tool, as before; the help says so.
- Math › Calculus gains min and max keys; the help card covers both forms.

**Packs**
- Least-mass box beam (38): the width, depth and wall of the lightest rectangular hollow section for a simply supported beam, under limits on stress, deflection (governing), wall slenderness by EN 1993-1-1 and depth.

**Display**
- A value that rounds to 1 of a unit takes that unit: 0.99999 m shows as 1 m, not 1000 mm.

**Checks**
- Against scipy.optimize and exact optima (a tank of least surface, Rosenbrock's valley, a test problem with ten constraints, a box of most volume, optima over ranges); an independent review's cases fixed (objectives that grow faster than the penalty, such as x·y·z, constraints with both sides zero at the guesses, strict inequalities, checks of equalities, guesses of zero, poles). 132 engine tests, with optimisation in the grammar fuzz, and 131 UI tests.

## 0.2.18 — 2026-12-04

Calculus: integrals and derivatives with units, and polynomial roots; a warning when a name of yours reads in a unit's place.

**Calculus**
- integral(f, x, a, b): the definite integral of an expression in a variable you name, with units (the units of f times those of x), drawn as ∫ on the sheet. Adaptive Gauss–Kronrod, to about 11 figures; an integrand that is unbounded inside the range is reported, with the point.
- derivative(f, x, x0) and derivative(f, x, x0, n): the first to fourth derivative at a point, drawn as d/dx; central differences extrapolated to a zero step (Ridders) from several first steps, about 10 figures for a smooth function.
- polyroots([v0, v1, …]): every root of a polynomial, complex roots in pairs.
- The variable belongs to the line: x keeps its own value elsewhere on the sheet.
- Math › Calculus keys and a help card.

**Units and names**
- A name of yours that is also a unit's symbol (m, s, h, L, A, K) reads as your name after a number, as before, but the line now says so: with a mass m defined, 998 kg/m^3 divides by it. Units in brackets are always units: 998 (kg/m^3), and the line says so when a name of yours is read that way.

**Checks**
- Integrals against scipy, derivatives against their exact values, the bracket rule and the warning in their own tests; an independent review's cases fixed (derivatives at large or temperature points, integrals that come out near zero, nested work, clash warnings missed or false). 127 engine tests, with calculus in the grammar fuzz, and 131 UI tests.

## 0.2.17 — 2026-12-03

HVAC: moist air (psychrometrics) with units, and rectangular ducts. This completes the engineering modules.

**Moist air**
- psy_w(T, RH) and psy_rh(T, W): humidity ratio and relative humidity; psy_dew(W) the dew point (the frost point below 0 °C), psy_wb(T, W) the thermodynamic wet bulb; psy_h(T, W), psy_v(T, W) and psy_rho(T, W) the enthalpy, volume and density; psy_t(h, W) the dry bulb from an enthalpy.
- By the ideal-gas relations of ASHRAE Fundamentals, with the saturation pressure over water (IAPWS-IF97) and over ice (IAPWS 2011), psy_pws(T); psy_w, psy_rh, psy_dew, psy_wb, psy_v and psy_rho take a total pressure other than sea level last.

**Ducts**
- deq_rect(a, b): the round duct with the same friction and flow as a rectangular one.

**Calc pack 37: air-handling unit cooling coil**
- Outdoor and return air mixed, then cooled and dehumidified: every state's humidity ratio, enthalpy, dew point and wet bulb, the coil's total load (57.2 kW) less the condensate's energy, its sensible heat ratio, and the coil, the dehumidifying (condensate forms, supply drier than the room) and the duct velocity checked.

**Window**
- Engineering › HVAC keys, a help card and the humidity ratio in the glossary; a new HVAC field among the calc packs.

**Checks**
- Every function against Python on its own (ASHRAE's relations written again with the iapws package's saturation), and against CoolProp's humid air below 0 °C (to 0.03 K on wet bulb and frost point); an independent review's cases fixed (wet bulb above the boiling point and near 0 °C, relative humidity above saturation, faster bisections, the pack's dehumidifying check). 123 engine tests, with the new functions in the grammar fuzz, and 130 UI tests.

## 0.2.16 — 2026-12-03

Mechanical and structural: stress, fatigue, columns, thick cylinders, bearings and gears.

**Stress and fatigue**
- vonmises, tresca and principal: the equivalent and principal stresses of plane stress.
- goodman, gerber and soderberg: fatigue safety factors from the alternating and mean stresses, the endurance limit and the strength.

**Structures and machine parts**
- buckling(E, I, A, L, K, Sy): a column's critical load, by Euler when slender and Johnson's parabola when short.
- lame_hoop and lame_radial: the stresses in a thick cylinder under pressure; press_fit: the contact pressure of a press fit.
- l10_ball and l10_roller: the basic rating life of a rolling bearing in hours.
- lewis(Wt, F, m, N): the bending stress of a spur gear tooth, with the 20° form factor lewis_Y(N).

**Calc pack 36: shaft fatigue and bearing life**
- A rotating shaft at a shoulder under reversed bending and steady torque: the endurance limit with its Marin factors, the fatigue safety factor by modified Goodman (2.24), first-cycle yield (5.25), the safety factor against diameter, and the bearing's L10 life (21 290 h).

**Window**
- Engineering › Mechanical keys, a help card and the modified Goodman line in the glossary. The calc packs' help lists every field and pack again.

**Checks**
- Every function against Python on its own (the formulas written again; the press fit also from the two parts' displacements); an independent review checked them against the textbook, and its fixes are in (Gerber with a mean stress of round-off, von Mises near the largest number, whole numbers of teeth, beyond 400 teeth towards the rack). 120 engine tests, with the new functions in the grammar fuzz, and 128 UI tests.

## 0.2.15 — 2026-12-03

Electrical: cables, short-circuit currents by IEC 60909, power-factor correction and symmetrical components.

**Cables**
- r_cu(L, A, T) and r_al(L, A, T): a conductor's resistance at its temperature, from the resistivities of IEC 60028 and IEC 60889.
- vdrop3 and vdrop1: the voltage drop of a three-phase or single-phase circuit from its current, length, resistance and reactance per length, and power factor (negative for a leading load).
- s_min(I, t, k): the least cross-section to carry a fault current for its duration (adiabatic, with the tabulated k).

**Short circuit (IEC 60909)**
- isc3(U, Z, c): the initial symmetrical current of a three-phase fault from the impedance to the fault, R + jX; ipeak(Ik, Z) its peak with κ from R/X; z_tr(U, S, uk) a transformer's impedance.

**Systems and machines**
- q_pfc(P, pf₁, pf₂): the capacitors to raise a load's power factor.
- symcomp(Va, Vb, Vc) and phases(V0, V1, V2): symmetrical components and back.
- l_line(D, r) and c_line(D, r): a transposed line's inductance and capacitance per length; n_sync(f, p): synchronous speed.

**Calc pack 35: short circuit at a switchboard**
- The largest three-phase fault current at a low-voltage switchboard fed from 11 kV through a 1000 kVA transformer and 30 m of cable, by IEC 60909 with the transformer's correction factor: 21.37 kA initial, 44.76 kA peak, with the breaker's breaking and making capacity checked, and the cables' cross-section against a fault at the start of one cable, by its thermal equivalent current.

**Window**
- Engineering › Electrical keys, a help card and symmetrical components in the glossary.

**Checks**
- Every function against Python on its own (the formulas written again; IEC 60909 for the pack); an independent review checked them against the standards and found overflow, negative and leading-load cases, all fixed. 117 engine tests, with the new functions in the grammar fuzz, and 127 UI tests.

## 0.2.14 — 2026-12-03

Process and heat transfer: heat exchangers by LMTD and ε-NTU, convection correlations, and the error function.

**Heat exchangers**
- lmtd(ΔT₁, ΔT₂) is the log-mean temperature difference of the two end differences; lmtd_F(T₁, T₂, t₁, t₂) the correction factor for one shell pass and an even number of tube passes. Streams that cross or do not exchange heat with each other, and temperatures one shell pass cannot reach, are refused with the reason.
- eff_counter, eff_parallel, eff_shell (one shell pass) and eff_cross (both fluids unmixed, by the usual approximate formula) give the effectiveness from NTU and Cr; ntu_counter and ntu_shell give the NTU needed for an effectiveness.

**Convection**
- nu_gnielinski and nu_dittus for flow in tubes, nu_cyl (Churchill–Bernstein) for a cylinder in crossflow, nu_vplate and nu_hcyl (Churchill–Chu) for natural convection. Values outside the range a correlation was fitted to are refused, with the range named.

**Transient conduction**
- erf(x) and erfc(x), to about 15 figures: the temperature in a semi-infinite solid after its surface changes.

**Calc pack 34: double-pipe heat exchanger**
- Water heated by water in counterflow, rated by ε-NTU: both film coefficients by Gnielinski from IAPWS properties, the overall coefficient through the wall and fouling, the duty and outlet temperatures, and the same duty by the LMTD method.

**Window**
- Engineering › Heat keys, a help card and ε-NTU in the glossary.

**Checks**
- Every function against Python on its own (the textbook formulas written again; scipy for erf and erfc; the LMTD correction factor also found through ε-NTU; Churchill–Bernstein against the textbook's worked example); the pack against Python with water by the iapws package; an independent review's edge cases (impossible temperatures, Cr near 0 and 1, tiny NTU, erfc near its switch) against exact answers. 114 engine tests, with the new functions in the grammar fuzz, and 126 UI tests.

## 0.2.13 — 2026-11-28

Pumps and fluids: pipe flow, pump specific speeds, orifice plates and pressure waves, with units.

**Pipe flow**
- fdarcy(Re, ε/D) is the Darcy friction factor: 64/Re for laminar flow, the Colebrook–White equation solved exactly for turbulent flow.
- pipe_dp(Q, D, L, ε, ρ, μ) is the pressure drop of a flow in a straight pipe, pipe_q(Δp, D, L, ε, ρ, μ) the flow for a pressure drop (exact, without iterating; held at Re 2300 across the friction factor's jump there), fhead(Q, D, L, ε, ν) the friction head. A range of flows gives the system curve in one line.

**Pumps**
- ns(Q, H, n) and nss(Q, NPSHr, n), the specific speed and suction specific speed, dimensionless, with the speed in rpm, rad/s or Hz.

**Flow measurement**
- orifice_m(d, D, Δp, ρ, μ) is the mass flow through a square-edged orifice plate with flange tappings by ISO 5167-2, the discharge coefficient found with the flow; with p₁ and κ for a gas. orifice_C and orifice_eps give the coefficient and the expansibility alone. Values outside the standard's limits are refused, with the limit named.

**Water hammer**
- wavespeed(K, ρ, D, e, E) is the speed of a pressure wave in a liquid-filled pipe with elastic walls.

**Calc pack 33: orifice plate flow meter**
- Water flow from a measured differential pressure by ISO 5167-2, with the water's properties from IAPWS: the flow, the coefficient at that flow, the standard's limits, the pressure lost for good, and the flow against differential pressure.

**Window**
- Engineering › Flow keys, a help card and the friction factor in the glossary. Functions of the engineering modules (signals and flow too) are drawn upright, as function names.

**Checks**
- Every function against Python on its own: Colebrook solved by scipy, ISO 5167-2 written out again, water by the iapws package; an independent review swept the Colebrook solution over 24,000 points and ISO 5167-2 over its whole range. 110 engine tests, with the new functions in the grammar fuzz, and 125 UI tests.

## 0.2.12 — 2026-11-28

Signal processing: sampled signals with units, their spectra, measures and filters.

**Sampled signals**
- A signal is a vector of samples with units: a range of times and a formula over it, i = 10 A*sin(2*pi*50 Hz*t), or a table column of measurements. The sampling rate is given as a frequency (5 kHz) or as the time step (0.2 ms).
- spectrum(x) gives the amplitude of each frequency in the signal's units, at the frequencies freqs(x, fs); fft(x) and ifft(X) the full complex transform, for any number of samples.
- fpeak(x, fs) finds the dominant frequency between the spectrum's lines; rms(x) and std(x) the rms value and standard deviation; thd(x, fs, f1) the total harmonic distortion, from 7 cycles of the fundamental, finding the fundamental near where it is given and the harmonics at its multiples. Frequencies in rad/s or rpm are read as cycles a second, as everywhere on the sheet.
- lowpass and highpass are Butterworth filters of order 1 to 10; filter(b, a, x) any difference equation (refused when unstable); movmean(x, n) a centred moving mean.
- trapz(y, x) integrates samples with units (trapz(P, t) is an energy); conv(a, b) convolves; hann(n) is a Hann window.

**Calc pack 32: motor current harmonics**
- A motor current with 5th and 7th harmonics, sampled as a recorder would: its spectrum, rms value and THD from the samples, checked against the hand results and the limits, the heat in the winding, and the fundamental filtered out.

**Window**
- A new Engineering tab holds the keys of the engineering modules: Properties, Dynamics (moved from the Math tab) and the new Signals.

**Checks**
- Every function against numpy and scipy.signal (transforms of many lengths, Butterworth filters of orders 1 to 10, the difference equation, rms, standard deviation, convolution, the trapezoidal rule); the pack against numpy on the same samples; an independent review's cases (angular frequencies, few cycles, constant signals, round-off in transforms) against exact answers. 106 engine tests, with signal functions in the grammar fuzz, and 124 UI tests.

**Fixes**
- The names of the engineering modules' functions (step, zeta, rms, std, filter …) stay free for a sheet's own programs and for symbols in exact maths, as they were before these modules.
- Dependencies updated for two security advisories (url, cookie).

## 0.2.11 — 2026-11-20

Dynamic systems: transfer functions with units, their responses and their stability margins.

**Transfer functions**
- Write a transfer function as a function of s: G(s) = K/(tau*s + 1), from names with units defined above. Sums, products, quotients and whole powers of s are allowed, and other transfer functions of s, so a loop C(s)*P(s) and its closed loop L(s)/(1 + L(s)) follow from their parts. Units are checked term by term, so G carries the units of its output over its input; a transfer function in plain numbers reads s in 1/s and times in seconds.
- Factors common to the top and bottom cancel, so a closed loop shows only its own poles.

**What follows from one**
- poles(G) and zeros(G) in rad/s (complex in pairs), dcgain(G) with its units, wn(G) and zeta(G) of the dominant poles.
- step(G, t) and impulse(G, t) in time, worked out through the matrix exponential (no step size to choose) for any order up to 20; step(G, t, 10 V) for a step of a given size. plot step(G, t) for t in 0 s .. 2 s draws the response.
- overshoot(G), risetime(G) (10 % to 90 %), settling(G) (to within 2 %) and peaktime(G), found on the exact response: right for repeated poles, poles decades apart and light damping.
- For a loop gain L(s): pm(L) and gm(L), the phase and gain margins, at the crossovers wgc(L) and wpc(L), wherever they are (the search widens to the gain's asymptotes). The phase margin is given between −180° and 180°.
- Math › Dynamics keys, a help card, and the transfer function in the glossary.

**Calc pack 31: DC motor speed control**
- A DC motor's speed held by a PI controller: the motor's transfer function from its equations with units, the closed loop's poles, overshoot, rise and settling times, the loop's phase margin, the step response and the Bode magnitude, checked against the requirements.

**Checks**
- Every figure checked against scipy.signal and the textbook formulas (overshoot e^(−πζ/√(1−ζ²)), peak time π/ω_d, the margins of 5/(s(s + 1)(s + 2))); the pack against its own design worked in scipy; an independent review's hard cases (20th order, poles eight decades apart, repeated and lightly damped poles, crossovers far from the poles) against exact answers. 102 engine tests, with transfer functions in the grammar fuzz, and 122 UI tests.

## 0.2.10 — 2026-11-20

Export to a .docx document and to a web page; hide and fold regions.

**Export**
- File › Export › Document writes the calc sheet as a .docx file (the open ISO/IEC 29500 format that word processors read): the title block with the client and logo, the summary of checks when the sheet prints one, headings, notes, every equation as an equation you can edit there, with its result, checks with PASS or FAIL and the utilisation, tables, material datasheets, plots and pictures, and the references at the end. The page size and margins are the sheet's own; units of the sheet's own show as written.
- File › Export › Web page writes one .html file that any browser shows, maths included, without the internet: to share or to put on an intranet.

**Hide and fold**
- Hide in Print (right-click a region, or Format › Region Style) keeps a region out of print and exports; it is still worked out and shown faint on the screen, tagged as hidden.
- The arrow beside a heading folds its section away on the screen while you work elsewhere; folded sections still print. The arrow keys step over a folded section, Move Up and Move Down carry it as one, a new region goes after it, and choosing a region inside it (from the checks list, say) opens it.
- Regions hidden in print are also left out of the summary of checks, CSV and the text file. Versions before 0.2.10 open these sheets but show and print every region.

**Checks**
- 98 engine tests (the .docx package read back: its parts and their checksums, equations, results, checks, a hidden region left out, page size and margins, pictures to size, materials, references, the sheet's own units; every pack exports) and 121 UI tests (folding, stepping over a fold, hiding, both exports with the plots of folded sections). Every earlier pack prints as before.

## 0.2.9 — 2026-11-20

Units of your own, templates and your company's title block.

**Units of your own**
- unit bbl_oil = 158.987 L defines a unit for the lines below: 2 bbl_oil, other units built on it (unit kbbl = 1000 bbl_oil), and a result shown in it from its unit menu. It belongs to its sheet (a template keeps it).
- It says when the symbol is a unit, a name anywhere on the sheet, or a word the sheet reads itself (for, to, sin), when the unit is an absolute temperature, zero, too large or a vector, and when a unit is used above its line.

**Templates**
- File › New › Save as template… keeps the open sheet under a name; its tile on File › New starts a new sheet with its regions, title block, units, figures and paper, dated today. A template of the same name is replaced only when asked; Delete asks first; sheets made from a template are not touched.

**Your company's title block**
- Title block › Use for new sheets keeps the company, client, prepared by, checked by and logo for every new sheet, pack and template; File › Options shows and changes them.

**Checks**
- 97 engine tests (units of the sheet's own: defined, used, shown, refused, kept to their sheet) and 113 UI tests (templates listed, opened, saved, replaced only when asked, deleted only when asked); random sheets with unit lines never panic. Every earlier pack prints as before.

## 0.2.8 — 2026-11-20

Differential equations with units.

**Differential equations**
- ode x'' = -k/m*x - c/m*x' for t in 0 .. 10 s from x = 1 cm, x' = 0 solves an equation in time from its starting values. Several equations are solved together: ode T' = (T_a - T)/tau, h' = … for t in … from T = 80 °C, h = 0 m.
- Units come from the starting values; each derivative must be its state's units per unit of time, and it says so when it is not. Temperatures in °C stay absolute.
- The line shows the values at the end and a plot of the solution. Each state (x, x') and each equation's derivative (x'') becomes a function of time for the lines below: x(2 s), x'(0.5 s), or a vector of times; in plots too.
- An adaptive Runge–Kutta method (Dormand–Prince 5(4)) with its own dense output keeps the solution within about one part in 10⁸ of the exact one, between its steps too. A trial step that overshoots (a square root of a level that dipped below zero) is retried shorter; a solution that blows up, is too stiff to follow, or cannot be worked out says at what time.
- Units are read as units on an ode line (0.5 m^3/h, 10 W/(m^2*K)); the derivative's units are checked at every step; a starting value given twice, a state named like the variable, or a bare 0 beside a temperature in °C are said.
- Primes are drawn as primes (x′, y″). A Math › ode key starts a line.
- New calc pack (30 in all): a tank draining through an orifice, solved in time and checked against its exact solution.

**Checks**
- 95 engine tests (decay, a spring, cooling in °C and a coupled pair against exact solutions; what it says when it cannot; the new pack) and 108 UI tests; random sheets with differential equations never panic. Every earlier pack prints as before.

## 0.2.7 — 2026-11-20

Data in and curve fitting.

**Data in**
- Copy cells in a spreadsheet and paste them on the sheet: they become a table. Paste them into a table's cell and they fill it from there, adding rows and columns as needed.
- Insert › From CSV reads a CSV or text file into a table. Tabs, semicolons or commas (whichever most lines share, with a title line above the table left out), decimal commas, thousands separators and quoted cells, line breaks inside quotes included, are read; a UTF-16 file is read too; a heading such as Q (m3/h) or H [m] gives each column its name and unit, and a second row of units is read too. What could not be read (an unknown unit, rows beyond 2,000) is said.

**Curve fitting**
- fit H(Q) = a + b*Q + c*Q^2 to Q, H finds a, b and c by least squares from two columns of data, each with its units (m, m/(m³/h), m/(m³/h)²), shows R², and defines H(Q) for the lines below.
- Any model that is a sum of terms, each proportional to one parameter, is fitted at once: polynomials, a + b/x, a*x + b*ln(x). Other models (A*exp(-t/tau), k*x^n) are fitted from a starting guess for each parameter, which also gives its unit.
- The parameters are the names the sheet does not define, or those listed after for; names the fit holds from the sheet are said. A fitted function keeps its own fitted values, even when a later fit uses the same names.
- It says when the data have an empty cell, when a parameter does not change the model, when a fit from guesses does not settle, and when R² is not defined (all y the same). Temperatures in °C stay absolute: fitting T in °C gives the intercept in °C and the slope in K.
- A vector may hold temperatures: [20, 30, 40] °C, as a range or a table column can.
- points(xs, ys) draws measured values on a plot beside the curves: plot H(Q), points(Q_d, H_d) for Q in 0 .. 150 m^3/h.
- New calc pack (29 in all): a pump curve fitted to test data, the system curve and the operating point, checked against an independent least-squares and root calculation.

**Checks**
- 92 engine tests (fits against independent results, linear and nonlinear; reading spreadsheet and CSV text; the new pack) and 107 UI tests (a fit and its plot, Insert › From CSV); random pasted text and random fit lines never panic. Every earlier pack prints as before.

## 0.2.6 — 2026-11-20

Water, steam and gas properties.

**Water and steam**
- Properties as functions with units, from any two of temperature, pressure, enthalpy, entropy or vapour fraction, in either order: water_h(400 °C, 40 bar), water_h(0.1 bar, s_1) after an expansion, water_x(0.1 bar, h_2) for the dryness, water_T(p, h).
- Density, specific volume, enthalpy, internal energy, entropy, cp, cv, speed of sound, viscosity, kinematic viscosity, thermal conductivity and Prandtl number; water_Tsat(p), water_psat(T) and water_sigma(T) for surface tension.
- IAPWS-IF97 from 0 °C to 800 °C up to 1000 bar and to 2000 °C up to 500 bar, near the critical point included; viscosity IAPWS 2008, conductivity IAPWS 2011, surface tension IAPWS 2014. Checked against the verification tables of the IAPWS releases.
- Wet steam (inside the saturation dome) mixes density, enthalpy and entropy by the vapour fraction; it says so when a property such as cp is not defined there.

**Gases**
- Air, nitrogen, oxygen, argon, carbon dioxide, hydrogen, helium and methane as ideal gases: gas_cp(air, T), gas_cv, gas_gamma, gas_h, gas_s(air, T, p), gas_rho(air, T, p), gas_mu, gas_nu, gas_k, gas_Pr, gas_M, gas_R.
- Heat capacity within about 0.4 % from 200 K to 3000 K (NASA Glenn polynomials); viscosity and conductivity within 0.2 % of reference correlations over each gas's range.

**Also**
- A range of temperatures or pressures gives a vector of properties, for a table or a plot.
- Math › Properties keys, and a help card with the ranges and accuracy.
- New calc pack (28 in all): a steam turbine Rankine cycle, checked against an independent IF97 calculation.

**Checks**
- 86 engine tests (the IAPWS verification tables, states within millikelvins of the critical point, viscosity check values, properties on a sheet, what it says out of range, the new pack) and 104 UI tests; random states and random sheets with property calls never panic. Every earlier pack prints as before.

## 0.2.5 — 2026-11-19

Small programs in a region.

**Programs**
- New region: Insert › Program. A few lines that decide and repeat, with units on every line: if, else if, else, for, while and break, each block closed by end.
- Run once, every name the program sets is defined for the lines below and shown as its result (total = 60 kN, n = 10).
- With a first line such as f_D(Re, k) = it is a function that returns a value: return 64/Re for laminar flow, or iterate the Colebrook equation and return f. Use it on any line, in a plot or in solve.
- for i in 1 .. 10, for x in 0, 0.5 m .. 3 m, or for F_i in F (each value of a vector).
- Drawn as maths, line by line, with the keywords in bold. Enter starts a new line; Tab indents the selected lines, Shift+Tab takes the indent away, and Ctrl+Z undoes either.
- It says what is wrong and on which line: a block without end, an else without if, a loop that never ends (stopped after 100,000 rounds), units that do not match. A plot or solve that calls a slow program function stops after 1,000,000 rounds on that line and says so.
- A function's working names are its own: names and expressions on the sheet with the same spelling are left as they were. A program that fails part way changes nothing on the sheet.
- New calc pack (27 in all): pipe flow in any regime, with the friction factor as a program and checked against a hand calculation.

**Checks**
- 81 engine tests (functions, loops, branches, break, recursion, errors and where they point, the limits on a plot or solve, the new pack), 103 UI tests (a program draws, Insert › Program, Tab and Shift+Tab); the random-sheet test writes programs too. Every earlier pack prints as before.

## 0.2.4 — 2026-11-18

Vectors and matrices with units.

**Matrices**
- Write a vector as [10, 0] kN and a matrix as [[2, -1], [-1, 2]] kN/m, with one unit for all its entries. It is shown in brackets, as on paper.
- K*u multiplies matrices, K + M and 2*K work entry by entry (two vectors multiply entry by entry, as for ranges; use dot for the dot product), K^2 and K^-1 are powers and the inverse, and K[1, 2] picks an entry (counting from 1).
- New functions: lsolve(A, b) for a linear system, inv, det, transpose, identity(n), dot, cross, norm, rows and cols.
- Units follow the algebra: lsolve of a stiffness in kN/m and loads in kN gives displacements in m; the determinant of a 2 × 2 in kN/m is in N²/m².
- It says what is wrong: different shapes, rows of different lengths, an index out of range, a singular matrix, entries in different units, or absolute temperatures (°C) in a matrix.
- Limits keep it quick: a matrix holds up to 10,000 values, and one factorisation serves lsolve, inv and det.

**Fixes**
- Several equations solved together (0.2.3) now cope with unknowns of very different sizes, such as a modulus in GPa beside a strain, and guesses far from the answer.

**Checks**
- 78 engine tests (products, inverse, determinant, linear systems with units, indexing, singular and badly scaled matrices, what it says when it cannot), 100 UI tests (a matrix draws in brackets); the random-sheet test writes matrices too. Every earlier pack prints as before.

## 0.2.3 — 2026-11-18

Several equations solved together.

**Systems of equations**
- solve now takes several equations, separated by commas, and an unknown for each, each from a starting guess: solve Q_1 + Q_2 = Q, K_1*Q_1^2 = K_2*Q_2^2 for Q_1 = 50 m^3/h, Q_2 = 50 m^3/h. Each unknown takes the unit of its guess, and every unknown is defined for the lines below and listed in the Variables panel.
- One equation can be solved from a guess too (solve exp(t) = 5 for t = 0), as well as in a range as before.
- When the equations cannot be solved it says why: more unknowns than equations, equations that do not fix every unknown (2x + 2y = 2 with x + y = 1), units that do not match, or no solution near the guesses.
- New calc pack (26 in all): parallel pipes, the flow split between two pipes that share a pressure drop, solved together and checked against a hand calculation.

**Checks**
- 76 engine tests (systems with and without units, the beam reactions, a resonance in mixed units, what it says when it cannot, the new pack), 99 UI tests; the random-sheet test writes systems too. Every earlier pack prints as before.

## 0.2.2 — 2026-11-11

Five more calc packs (25 in all), each checked against a hand calculation.

**New calc packs**
- Bolted flange: the operating and gasket-seating bolt loads and the bolt area needed against the bolt area provided (ASME Section VIII Division 1, Appendix 2).
- Tank heating time with heat losses: the exact time for a heater to bring a well-mixed tank to temperature while it loses heat, against the time allowed.
- Three-phase load: line current, apparent and reactive power, the capacitor bank for power-factor correction (kvar and µF per phase) and the current after correction against the cable rating.
- Helical compression spring: rate, deflection and shear stress with the Bergsträsser factor, music wire's strength from its diameter, against the static allowable.
- Flat belt drive: wrap angle, belt speed, tight- and slack-side tensions, driven speed and belt length, against the rated tension.

**Equations with their numbers**
- An angle is put in as radians: R = e^(μθ) = e^(0.3·2.84 rad), not e^(0.3·162.7°), which read as 48.8 in the exponent.

**Checks**
- 74 engine tests (each new pack against its hand calculation), 99 UI tests. The earlier packs print exactly as before. An independent engineering check of the five packs agreed with every equation, input and result; it corrected two section numbers in the references and asked for wording that stays true when inputs change.

## 0.2.1 — 2026-11-11

Materials: the properties of about 250 materials, from Datum Atlas, as names with units on the sheet.

**Material regions**
- Insert › Material opens a library of 252 materials (metals, polymers, elastomers, ceramics and glasses, composites, foams and natural materials) with a search: S355, 6061, nylon, oak, alumina.
- Pick one and give it a short name such as steel: its properties become names with units for the lines below — ρ_steel, E_steel, G_steel, ν_steel, σ_y,steel, σ_ts,steel, σ_c,steel, σ_e,steel, ε_f,steel, T_max,steel, λ_steel, α_steel, c_p,steel, ρ_e,steel and the others the material has.
- Choose typical values (the middle of each range), or the low or the high end.
- The region shows a small datasheet on the sheet and in print: each property with its value, unit, range and source.
- The values are kept in the sheet when the material is picked, so a calculation reads the same when the library is updated later.
- The library comes from Datum Atlas (MIT), where each value names its source. Atlas marks its values as typical ranges for generic grades, still being referenced, and the datasheet says so: for design, check the standard or the supplier's datasheet.
- New units: µΩ and nΩ.

**Checks**
- 69 engine tests (new: every one of the 252 materials worked out in SI and US units; S355's values and units; low and high ends; a sheet keeps its values; what a material region says when it cannot; damaged material data), 99 UI tests (the datasheet, the picker on the real library, a search, a pick and a rename). Every pack prints as before. The Windows install check passes.
- An independent review before release found that renaming a material region that named only its material dropped the material, that two materials could get the same suggested name (S355 and 304 are both "steel") and the second replaced the first without a word, and that elongation lost its % on US sheets. The suggested name is now unique (steel, steel2), a reused name gets a warning, renaming keeps the material, and % stays.

## 0.2.0 — 2026-11-11

Exact maths: fractions that stay fractions, and algebra on expressions.

**Algebra**
- simplify, expand and factor work on expressions. Names that are not defined are symbols (x, y, π); plain numbers defined above are put in.
- expand((x + 1)^2) gives x² + 2x + 1; simplify((x^2 - 1)/(x - 1)) gives x + 1; factor(2*x^2 - x - 1) gives (2x + 1)(x − 1); factor(6*x^2*y + 9*x*y) gives 3xy(2x + 3); factor(x^3 - 6*x^2 + 11*x - 6) gives (x − 1)(x − 2)(x − 3).
- y = expand((x + 1)^3) keeps the expression in y, so factor(y) works on a later line.
- The coefficients are exact fractions, never rounded. Exact maths works on numbers, names, + − × ÷ and whole powers; a line with units, functions such as sin, or a decimal that is not a fraction says so.
- Math › Algebra has keys for the three; Help › What Is This Tool? › Algebra explains them.

**Fractions**
- View › Fractions shows results that are fractions as fractions (1/3, not 0.3333; 0.1 + 0.2 is 3/10) and whole numbers in full. It is saved with the sheet and off by default, so engineering sheets keep their decimals. π, √2 and other numbers that are not fractions stay decimals.

**Checks**
- 62 engine tests (new: algebra worked by hand, a thousand random polynomials whose factors multiply back and whose fractions cancel, fractions shown exactly, the slowest inputs in under a second), 93 UI tests. Every pack prints as before. 36,000 more random sheets with the new functions. The Windows install check passes.
- An independent review before release found that a short line of nested powers could fill memory and close the app, that a very large power could wrap round to x⁰, and that some answers read ambiguously as text (x + 1/x − 1); powers above 1000 are now refused at once, and text is bracketed where it needs to be: (x + 1)/(x − 1), 1/(2x), (2/3) m. A name given a value after an expression drops the expression, and names that are defined further down, have an error, or are functions are refused instead of taken for symbols.

## 0.1.12 — 2026-11-11

Every release is now installed and used on a clean Windows machine before it is published.

**Windows install check**
- A new check runs on GitHub's Windows machines for every change and before every release. It installs the previous release, then the new one over it (as the in-app updater does), and checks the version, the publisher (Datum) and that .dcalc files open with Datum Calc.
- It then uses the installed app as a person would: it opens a sheet double-clicked in Explorer, checks its maths and results, makes an edit, sees Save changes? before New, opens the print preview and keeps a recovery copy. Then it ends the app as a crash would, and checks that the unsaved work is offered back, that Discard removes it and that a calc pack opens and works out. Last, it uninstalls and checks nothing is left.
- A release is not published unless all of this passes.

**Other**
- The README's family table shows its app icons again.
- Comments describe features only; README and NOTICE end with a note on trademarks.
- The window is now made by the app from its settings, so the install check can reach it; nothing changes for users.

## 0.1.11 — 2026-11-01

Complex numbers and units, completed: AC circuits in the frequency domain, Bode plots, and any result in any unit of its kind.

**Frequency-domain analysis**
- Phasors as magnitude and angle: V = 230 V∠-30° (∠ is on Math › Complex; or type /_). A bare number after ∠ is in degrees (230∠-30). ∠ binds before × but not inside a power: 2*10∠90° is 20j, 10^2∠30° is 100∠30°.
- par(Z1, Z2, …) puts impedances in parallel; db(H) is a ratio in decibels, 20·log₁₀|H|.
- sin, cos, tan, sinh, cosh and tanh work on complex values (transmission lines, cosh(γl)), as exp, ln and sqrt already did.
- Tables hold complex values: a formula column such as R + j*2*pi*f_t*L gives an impedance per frequency, and a cell can be typed as 3 + 4j with the column's unit.
- Log frequency axes: plot db(H(f)), arg(H(f)) for f in 10 Hz .. 100 kHz log draws a Bode plot, with points spaced evenly in decades and the decades labelled.
- New calc pack (20 in all): RC low-pass filter, with its cut-off frequency, gain and phase at a frequency to suppress, and both Bode plots; checked against a hand calculation.

**Units: one kind, several meanings**
- ω = 2*pi*f (and 2*pi/T) shows in rad/s, and ω/(2*pi) in Hz again; 1/(2*pi)*sqrt(k/m) is a natural frequency in Hz. Nothing worked out from ω, such as ωL/R or 1/(1 + jωτ), is mistaken for an angle. A plot over ω, or of ω and f together, reads in the axis' own unit.
- Hz counts cycles and rpm revolutions: 50 Hz shown in rpm is now 3000 rpm (it read 477.5), and 314.2 rad/s shown in Hz is 50 Hz. rad/s is in the unit menu of every frequency.
- A kind with no usual unit of its own is written in named units instead of base units: W/m, m·K/W, J·s, N·s, V/m, W/K (it was kg·m/s³ or m²·kg/s). Every such label can be typed back as a unit, including 1/(m·s) and powers written as m⁴. Heat flux shows in W/m² (BTU/(h·ft²) in US units), mass flux in kg/(m²·s), a moment of inertia in kg·m².
- Any result can be shown in any unit of its kind: its unit menu › Other unit…, then type it (kN*mm, lbf*in, W/(m^2*K)). A unit that does not fit says so on the line.

**Checks**
- 57 engine tests (new: angular frequency and named units, complex AC analysis with ∠, par, db, complex trigonometry and complex tables, the RC filter with its log plots; every automatic label for 624 kinds typed back), 89 UI tests (Other unit…, Bode plots on a log axis, the Complex keys). Every earlier pack prints exactly as in 0.1.10. 18,000 more random sheets with the new syntax. An independent review of the changes found seven issues before release (among them 1/(2π)·√(k/m) shown in rad/s, and a plot over ω scaled by 2π); all fixed, with tests.

## 0.1.10 — 2026-10-30

Unsaved work is safer: New, Open and an update ask first. Fixes found by an independent review of 0.1.8 and 0.1.9.

**Unsaved work**
- New, Open, a calc pack, a recent sheet, Getting Started and installing an update now ask “Save changes?” when the sheet has unsaved changes. Before, they replaced it without asking; only closing the window asked.
- An update writes a recovery copy of unsaved work before the window closes, so the new version offers it back (not when you chose Don't save).
- An update installs only once its checksum has been compared with SHA256SUMS.txt.
- The recovery box names the copy it offers, and Recover or Discard acts on that copy only. With two copies and two windows starting together, Discard in one window could delete a copy the other had not shown.
- A window that cannot lock its recovery copy tries another name, and a lock made in the last minute is never cleaned away, so a running window's copy never looks abandoned.
- A sheet saved under a name typed without .dcalc gets the extension, so Explorer opens it with Datum Calc; it never replaces an existing file without asking.

**Results**
- A torque typed with its unit (50 N*m) keeps reading in N·m in later lines (M2*2 = 100 N·m, not 100 J); 50 J stays an energy. A torque times an angle is work, in J.
- A unit after brackets gives a plain or complex number its unit, (8 + 6j) Ω; on a value that already has units, such as (F/A) MPa, it is an error that points to the unit menu, as before 0.1.8.
- A complex number written out (Z = (8 + 6j) Ω) is an input, so its value is not repeated; 0j is real.
- Getting Started shows torque and complex numbers.

**Checks**
- 54 engine tests and a shell test, 86 UI tests (Save changes? before New, a pack and a recent sheet; Cancel and Don't save). Recovery tried again in the real window with two copies and two windows. 12,000 more random sheets.

## 0.1.9 — 2026-10-30

Safer recovery when several sheets are open, two more calc packs, and smaller fixes.

**Recovery**
- Each Datum Calc window keeps its own recovery copy. Two sheets double-clicked in Explorer run as two windows; before, they shared one copy, and closing or saving one deleted the other's. A copy is offered again only when the window that kept it is no longer running (closed without saving, or crashed).
- Discard in the “Recover unsaved work?” box now deletes the copy; closing the box with × keeps it for next time. A copy kept by 0.1.8 is still offered.

**More calc packs** (19 in all)
- Heat loss from an insulated pipe: radial conduction through the insulation and the outer surface coefficient in series, the heat lost per metre and along the line, and the surface temperature for personnel protection.
- Fillet weld in shear: the simplified method for a pair of fillet welds, with the minimum throat and length.
- Each is checked against a hand calculation in the tests.

**Smaller fixes**
- j (or i) is drawn upright in equations when it is the imaginary unit, as in the results; a name of the sheet called j stays italic.
- A check on absolute temperatures (29.6 °C ≤ 60 °C) shows no utilisation; a ratio of kelvins meant nothing.

**Checks**
- 54 engine tests, 82 UI tests (Discard and × in the recovery box); 18,000 more random sheets. Recovery was tried in the real window: a crashed window's copy offered and recovered, a running window's copy never offered, Discard, a copy from 0.1.8, and two windows at once.

## 0.1.8 — 2026-10-30

What visitors asked for: complex numbers for AC circuits, and torque in N·m.

**Complex numbers**
- Type 4j (or 4i) for an imaginary number, and j (or i) on its own for the imaginary unit: Z = R + j*omega*L. A name on the sheet called j or i takes their place; 4j stays imaginary.
- A unit after brackets applies to all of them: Z = (8 + 9.42j) Ω.
- +, −, ×, ÷ and powers work on complex values, as do sqrt, exp, ln, abs (the magnitude), sum and mean. New functions: re, im, arg (the angle), conj and polar(r, θ).
- Results show as (3 + 4j) Ω, or as magnitude and angle (5∠53.13° Ω) with View › Polar, saved with the sheet. Equations with their numbers show the complex values too.
- Checks, comparisons, solve, plots, ranges and tables work on real values and say so: compare abs(I), plot abs(Z) or arg(Z).
- New calc pack (17 in all): AC circuit, an R–L load with a capacitor in parallel for power-factor correction, with its impedance, current phasor, complex power and power factor checked against a hand calculation.

**Torque**
- A force times a length shows in N·m (lbf·ft in US units), and so does a power over a speed: 120 N × 0.35 m = 42 N·m, not 42 J. A power times a time still shows in J.
- N·m, kN·m, N·mm, MN·m, lbf·ft, lbf·in and kip·ft are in the unit menu of every torque and energy result.

**Checks**
- 52 engine tests (three new ones for complex numbers, torque and the AC pack, with the hand values first), 80 UI tests. The random-sheet test now also writes complex numbers and units after brackets; 24,000 more random sheets came through without a fault.

## 0.1.7 — 2026-10-29

- Windows now lists the publisher as Datum.

## 0.1.6 — 2026-10-28

Safer saving, three more calc packs, a summary of checks on the printed sheet, figures per sheet, Duplicate and Insert Above.

**More calc packs** (16 in all)
- Pipe wall thickness for internal pressure, with corrosion allowance and mill tolerance, against the nominal wall of the schedule.
- Column buckling (Euler): critical load, critical stress, slenderness, the load against the critical load with a safety factor, and whether Euler's formula applies.
- Cable voltage drop (three-phase): from resistance and reactance per km, as a percentage of the line voltage, against a limit.
- Each is checked against a hand calculation in the tests.

**Printing**
- Print › Summary of checks at the start: a box at the top of the first page lists every check with both values, the utilisation and PASS or FAIL, and says whether all pass. It is saved with the sheet.

**Editing**
- View › Figures sets how many significant figures this sheet shows (3 to 6); the engine always works at full precision.
- Duplicate (Ctrl+D) copies a region below it with its style and unit; Insert Above (Ctrl+Shift+M) adds an equation above the selected one. Both are on Home › Arrange.

**Results that read better**
- A check reads in the unit its value is shown in: 0.95 % ≤ 3 %, not 0.0095 ≤ 0.03.
- An input whose unit has no counterpart in the other unit system keeps its own unit (0.193 ohm/km on a US sheet). Electrical units and cP are used the same way in both systems.
- Specific energy and head on a US sheet show in BTU/lb.

**Sturdier**
- Saving writes to a temporary file first and then replaces the sheet in one step, so a crash or a full disk never leaves a half-written sheet.
- Files over 64 MB are refused; bytes that are not text are replaced, so a damaged sheet still opens as far as it can. Very long texts, huge pictures and oversized tables in a file are cut to the limits; an edit beyond them is refused with a message.
- If one region (or the Variables panel) ever cannot be drawn, it shows a short note and the rest of the window keeps working. A utilisation that is not a number shows nothing instead of stopping the panel.
- Every pack is saved, reopened and damaged hundreds of times in the tests; another 72,000 random sheets ran without a failure.

## 0.1.5 — 2026-10-28

A bigger release: equations shown with their numbers, three more calc packs, a list of every check, and a round of hardening that found and fixed four ways the engine could fail.

**Equations with their numbers** (View › Numbers)
- Each equation is shown a second time with the values put in, as on a hand calculation: P = ρ g Q H/η = 998 kg/m³ · 9.807 m/s² · 120 m³/h · 45 m / 0.75 = 19.57 kW. Each value appears in the unit it is shown in on its own line. The setting is saved with the sheet and printed.

**More calc packs** (13 in all)
- Shaft torsion: torque from power and speed, shear stress, the smallest diameter for an allowable stress, and the angle of twist (shown in degrees).
- Tank volume, liquid mass, bottom pressure and fill time (times of an hour or more show in hours).
- Thermal expansion of a pipe: free growth, and the stress and force if it were fully restrained, with a FAIL that shows why the line needs a loop.
- Each is checked against a hand calculation in the tests, like the first ten.

**Checks**
- The side panel lists every check with its utilisation and PASS or FAIL; click one to go to it.
- On a check line the badge now comes straight after the check, before its note.

**Sturdier**
- A line with thousands of brackets or signs inside each other could stop Datum Calc; lines are now limited (60 levels, 1,000 symbols) with a clear message, and the sheet is worked out on its own thread with plenty of room.
- A range with a tiny step (x = 0, 1e-300 .. 1) could stop Datum Calc; it now says a range holds at most 100,000 values.
- A unit power such as m^999 was quietly cut to m^127; powers of units above 60 now give a clear message.
- Results beyond about 10³⁰⁸ now say so instead of showing nothing; numbers too small to matter (below 10⁻³⁰⁰) show as 0.
- A square or cube root of a value carrying rotation (such as a torque worked out from rpm) no longer gives a units error.
- Over 100,000 random sheets (random equations, units, tables, checks, solve and plot) and 20,000 random unit strings and numbers are now worked out in the tests, in both build types, without a failure.

**Smaller**
- Degrees read 0.22° (no space). The Home tile counts the packs. Pasted pictures are limited to 4 MB.

## 0.1.4 — 2026-10-28

A Getting Started sheet, inputs that keep their units, clearer numbers, and calc packs that convert to US units.

**Getting started**
- File › Home › Getting Started (and Help › Getting Started) opens a short sheet that shows how Datum Calc works by example: inputs with units, equations and results, temperatures, a check, a function with solve and plot, and a table. Change any line and watch the rest follow.

**Results**
- An input keeps the unit you typed it in: `I = 8356 cm^4` shows 8356 cm⁴, not 83.56×10⁶ mm⁴. In a sheet set to US units, metric inputs are shown in US units (and the other way round).
- Large numbers keep only their significant figures and are grouped in threes: a Reynolds number shows as 274 900.

**Calc packs**
- In a sheet set to US units, every pack result converts (psi, ksi, in, ft, gpm, hp, °F). Moments stay in kN·m, torque in N·m and apparent and reactive power in kVA and kvar, because those units cannot be told apart from energy and power automatically.

## 0.1.3 — 2026-10-28

Ten ready calc packs, notes on every line, copying results and CSV export: the convention build.

**Calc packs** (File › New from pack)
- Rotating equipment: pump power, efficiency and motor size; NPSH available against NPSH required; pump curve against system curve (the operating point, plotted and solved); compressor polytropic head and power.
- Process: pipe pressure drop (Darcy–Weisbach with the Colebrook friction factor solved); heat exchanger duty and LMTD.
- Mechanical: thin-walled pressure vessel (hoop and longitudinal stress, required thickness); beams (simply supported and cantilever deflection and bending stress); bolt preload and tightening torque.
- Electrical: motor full-load current, apparent and reactive power, starting current.
- Each pack has its inputs at the top (highlighted), results and checks below, and its textbook or standard at the end. Each is checked against a hand calculation in Datum Calc's tests.

**Notes on a line**
- Text after `#` describes the line and shows beside it: `Q = 120 m^3/h  # rated flow`.

**Exchange**
- Right-click a region: Copy Result (`19.61 kW`, to paste into a spreadsheet or a report), Copy as LaTeX, Mark as Input, Move, Delete.
- File › Export › Inputs and results (CSV): every named value with its unit and whether it is an input or a result, and every check with PASS or FAIL and its utilisation.

## 0.1.2 — 2026-10-28

Tables, pictures and the list of every unit; a fix for gravity after a unit.

**Tables**
- Insert › Table: a small grid with a name and a unit for each column, such as a pump curve from its data sheet. Each column becomes a vector you can use below it: `H_at(q) = interp(q, Q_d, H_d)`.
- A cell without a unit takes the column's unit; a column with a formula (`rho*g*Q_d*H_d`) is worked out value by value and shown in its unit.
- Double-click a table to edit it: type from cell to cell, Enter moves down (and adds a row at the bottom), + Row and + Column grow it, Done saves it as one change you can undo.

**Pictures**
- Insert › Picture adds a sketch or a photo, such as a free-body diagram, with a caption. Paste a picture (Ctrl+V) to add it straight away. Format › Picture sets its size.

**Units, constants and functions**
- Units › All Units lists every unit by kind with its name and SI units; Math › All Functions lists the functions and constants. Search, then click one to type it into the region you are editing.

**Printing**
- Tables and pictures print with the sheet; a region that does not fit moves to the next page instead of being cut.

**Fixed**
- `1000 kg/m^3*g` read the g as grams; it is now gravity. The constants, a function's own parameters and the variable after `for` are never read as units.

## 0.1.1 — 2026-10-28

The engine arrives: every equation is worked out with its units, shown as maths, and checked.

**Units**
- About 200 units: SI with prefixes and US customary (m, mm, in, ft; kg, lb; N, kN, lbf, kip; Pa, kPa, MPa, bar, psi; J, kWh, BTU; W, kW, hp; m³/h, gpm, L/s; rpm, rad/s; and many more). Every factor is tested against the published NIST value.
- Write units after a number: `120 m^3/h`, `2.5 kN*m`, `1.2 W/(m^2*K)`, `9.81 m/s²`.
- Adding metres to seconds is an error on that line, and the wrong part of the line is underlined.
- Temperatures in °C and °F are handled correctly: 20 °C − 10 °C is a difference of 10 K, the mean of two temperatures stays a temperature, and −40 °C is −40 °F.
- Results are shown in a sensible unit (18.4 kW, 2.5 MPa, 250 mm) for the sheet's unit system (SI or US). Click ▾ after a result to show it in another unit.

**Equations**
- Every line is drawn as maths: fractions, roots, powers, subscripts (`sigma_allow` → σ with “allow” below) and Greek letters by name.
- + − × ÷, powers, brackets; sqrt, sin, cos, tan (in radians, or with `deg`), ln, log, exp, min, max, abs, round, if, sum, mean, interp, hypot.
- Your own functions: `f(x) = 3*x^2 + 2`. Ranges: `x = 0, 0.1 .. 10`.
- Constants: g, π, e, R, σ_SB (Stefan–Boltzmann). A name on the sheet takes the place of a constant.
- A name used before it is defined says so, and an error never stops the rest of the sheet.

**Checks, solve and plot**
- `check sigma <= sigma_allow` shows a green PASS or a red FAIL with both values and the utilisation (0.82 means 82 % used).
- `solve … for x in a .. b` finds the value that makes both sides equal in the range, for example the Colebrook friction factor or a pump's operating point.
- `plot H_pump(Q), H_sys(Q) for Q in 0 m^3/h .. 150 m^3/h` draws the curves, with a crosshair and a PNG button.

**The window**
- A Variables panel lists every name with its value and unit; click one to go to its line. The checks that pass and the lines with errors are counted there and in the status bar.
- The printed calc sheet shows the maths, the results and the PASS/FAIL badges.

## 0.1.0 — 2026-10-28

The first release of Datum Calc: the window, the calc sheet, saving and opening, printing, and updates from day one.

**The calc sheet**
- A page (A4 or Letter) with a title block: project, calc number, title, prepared by, checked by, date and revision, your company and logo.
- Math, text and check regions, read top to bottom like a calculation on paper. Ctrl+M adds an equation, Ctrl+T a text region; Enter ends an equation and starts the next one.
- Mark regions as inputs (highlighted), headings, notes or references.
- Move regions with Alt+↑ and Alt+↓; undo and redo every change.
- The Math tab types Greek letters, operators and functions into the region you are editing; the Units tab types units.
- This release keeps what you type; the engine that works out the results with their units arrives in 0.1.1.

**Files**
- Sheets save as `.dcalc` files. A damaged file opens with every region that can still be read.
- A recovery copy is kept while you work; recent sheets are listed on the File page.

**Printing**
- File › Print shows the pages: the title block on every page, "Page x of y" at the bottom and the references at the end. Choose Save as PDF to make a PDF.

**The family window**
- Ribbon (Home, Insert, Math, Units, Check, View, Help, and Format for the selected region), Tell me (Ctrl+K), a ? beside every tool, Options, light, dark and auto themes.
- File › Updates checks GitHub for new versions and installs them after checking their SHA-256 checksum.
