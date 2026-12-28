// Title bar, quick access toolbar, Tell Me and the ribbon.
import { For, Show, JSX, createSignal, createMemo, onMount, onCleanup } from "solid-js";
import { out, tab, setTab, setBackstage, openMenu, openDialog, closeDialog, theme, setTheme, selId, zoom, setZoom, act, pane, togglePane, toast, kept, lockRegions } from "./store";
import { C, ALL_CMDS, typeText } from "./cmds";
import * as D from "./dialogs";
import { Icon } from "./ui";
import { Help, helpCard, HELP } from "./help";
import { pickPicture } from "./sheet";
import { lists, template } from "./panes";

const B = (p: { i: string; l: string; run?: (e: MouseEvent) => void; big?: boolean; on?: boolean; off?: boolean; dd?: (e: MouseEvent) => void; title?: string }) => p.big && p.run && p.dd ? (
  // Split button: the picture runs the command, the label opens the menu.
  <div class="rbw big splitbig" classList={{ on: p.on }}>
    <button class="rb top" title={p.title ?? p.l} onClick={e => p.run!(e)}><Icon n={p.i} /></button>
    <button class="rb bot" title={`${p.l} options`} onClick={e => p.dd!(e)}><span>{p.l}</span><b class="car">▾</b></button>
  </div>
) : (
  <div class="rbw" classList={{ big: p.big }}>
    <button class="rb" classList={{ big: p.big, on: p.on }} disabled={p.off} title={p.title ?? p.l} onClick={e => (p.run ?? p.dd)?.(e)}><Icon n={p.i} />{p.big ? <span>{p.l}{p.dd && !p.run ? " ▾" : ""}</span> : <span>{p.l}</span>}{!p.big && p.dd && !p.run && <b class="car">▾</b>}</button>
    {p.run && p.dd && <button class="rb split" onClick={e => p.dd!(e)}>▾</button>}
  </div>
);
/** Closes the open folded group (if any) and drops its outside-click listener. */
let closeFold = () => {};
const G = (p: { l: string; h?: string; children: JSX.Element }) => {
  let g!: HTMLDivElement;
  // Folded (a narrow window): one button with the group's name opens its commands, named, below it.
  const open = (e: MouseEvent) => {
    const was = g.classList.contains("open"), btn = e.currentTarget as HTMLElement;
    closeFold();
    if (was) return;
    const r = btn.getBoundingClientRect(), items = g.querySelector<HTMLElement>(".items")!;
    g.classList.add("open"); btn.setAttribute("aria-expanded", "true");
    items.style.left = `${Math.max(4, Math.min(r.left, innerWidth - items.offsetWidth - 8))}px`;
    items.style.top = `${r.bottom + 2}px`;
    const off = () => { g.classList.remove("open"); btn.setAttribute("aria-expanded", "false"); removeEventListener("mousedown", close, true); closeFold = () => {}; };
    const close = (ev: MouseEvent) => { const t = ev.target as Node; if (!items.contains(t) && !btn.contains(t)) off(); };
    addEventListener("mousedown", close, true);
    closeFold = off;
  };
  const ran = (e: MouseEvent) => { if (g.classList.contains("open") && (e.target as Element).closest("button") && !(e.target as Element).closest(".split, .bot")) setTimeout(() => closeFold(), 0); };
  return <div class="grp" ref={g} role="group" aria-label={p.l}><div class="items" onClick={ran} onKeyDown={e => { if (e.key === "Escape" && g.classList.contains("open")) { closeFold(); (g.querySelector(".gfold") as HTMLElement).focus(); } }}>{p.children}</div><button class="gfold" title={p.l} aria-haspopup="true" aria-expanded="false" onClick={open}><span>{p.l}</span> ▾</button><div class="cap">{p.l}{p.h && <Help k={p.h} />}</div></div>;
};
const S_ = (p: { children: JSX.Element }) => <div class="stack">{p.children}</div>;
/** A named button that types into the selected line (| marks where the cursor goes). */
const T = (p: { l: string; t: string; title: string; line?: boolean }) => <B i="fx" l={p.l} title={p.title} run={() => typeText(p.t.replace("|", ""), p.t.length - 1 - p.t.indexOf("|"), p.line)} />;
const short = (d: string) => { const t = d.split(/[;:(]| \u2014 /)[0].trim(); return t[0].toUpperCase() + t.slice(1); };
/** A field's functions as a menu: what each one gives, with its name. */
const F = (p: { g: string; l: string }) => <B i="fx" l={p.l} title={`Functions for ${p.l.toLowerCase()}`} dd={e => openMenu(e, [...(lists()?.groups.find(x => x[0] === p.g)?.[1] ?? []).map(f => ({ label: short(f[1]), keys: f[0].split("(")[0], run: () => { typeText(...template(f[0])); } })), "-" as const, { label: "All functions, with a search…", run: () => togglePane("functions", true) }])} />;

const UNITS: [string, string[]][] = [
  ["Length", ["m", "mm", "km", "in", "ft"]], ["Mass", ["kg", "g", "t", "lb"]], ["Force", ["N", "kN", "MN", "lbf", "kip"]], ["Pressure", ["Pa", "kPa", "MPa", "bar", "psi"]],
  ["Energy", ["J", "kJ", "kWh", "BTU"]], ["Power", ["W", "kW", "MW", "hp"]], ["Flow", ["m^3/h", "L/s", "gpm"]], ["Speed", ["m/s", "rpm", "rad/s"]], ["Temperature", ["°C", "K", "°F", "delta°C"]],
];
const unitMenu = () => UNITS.map(([l, us]) => ({ label: l, sub: us.map(u => ({ label: u, run: () => typeText(` ${u}`) })) }));

/** Tell Me / command search (Ctrl+K, Alt+Q). */
export const palette = () => openDialog(() => {
  const [q, setQ] = createSignal(""), [k, setK] = createSignal(0);
  const list = createMemo(() => { const s = q().toLowerCase(); return ALL_CMDS.filter(c => c[0].toLowerCase().includes(s)).slice(0, 14); });
  const go = (i: number) => { const c = list()[i]; if (c) { closeDialog(); setTimeout(() => c[1]()); } };
  let input!: HTMLInputElement;
  const back = document.activeElement as HTMLElement | null;
  onMount(() => input.focus());
  onCleanup(() => { if (back?.isConnected) back.focus(); });
  return (
    <div class="ov top" onMouseDown={e => e.target === e.currentTarget && closeDialog()}>
      <div class="pal" role="dialog" aria-modal="true" aria-label="Tell me what you want to do">
        <input ref={input} placeholder="Tell me what you want to do" role="combobox" aria-label="Tell me what you want to do" aria-expanded="true" aria-controls="pal-list" aria-autocomplete="list" aria-activedescendant={list().length ? `pal-${k()}` : undefined} value={q()} onInput={e => { setQ(e.currentTarget.value); setK(0); }}
          onKeyDown={e => { if (e.key === "Tab") e.preventDefault(); else if (e.key === "ArrowDown") { e.preventDefault(); setK(Math.min(list().length - 1, k() + 1)); } else if (e.key === "ArrowUp") { e.preventDefault(); setK(Math.max(0, k() - 1)); } else if (e.key === "Enter") { e.preventDefault(); go(k()); } else if (e.key === "Escape") closeDialog(); }} />
        <div class="pl" id="pal-list" role="listbox" aria-label="Commands"><For each={list()}>{(c, i) => <button id={`pal-${i()}`} role="option" tabindex="-1" aria-selected={i() === k()} classList={{ on: i() === k() }} onMouseEnter={() => setK(i())} onClick={() => go(i())}><span>{c[0]}</span>{c[2] && <kbd>{c[2]}</kbd>}</button>}</For></div>
      </div>
    </div>
  );
});

/** The ribbon can be collapsed to its tab names (Ctrl+F1, double-click a tab, or the arrow at the right) to give the
 *  sheet more room on a small screen; a tab clicked then shows the ribbon over the sheet until you click a command
 *  or elsewhere. Kept between sessions. */
export const [ribbonMin, setRibbonMin] = kept("ribbon-min", false);
const [peek, setPeek] = createSignal(false);
export const toggleRibbon = () => { setPeek(false); setRibbonMin(!ribbonMin()); };
const tabBtn = (e: Event) => !!(e.target as Element).closest("button:not(.file):not(.ribmin)");
addEventListener("mousedown", e => { if (peek() && !(e.target as Element).closest?.(".ribbon, .tabs")) setPeek(false); });
export const TitleBar = (p: { update: string | null }) => (
  <header class="top">
    <div class="bar">
      <div class="qat">
        <img src="logo.svg" alt="" class="logo" />
        <button title="Save (Ctrl+S)" onClick={() => C.save()}><Icon n="save" /></button>
        <button title="Undo (Ctrl+Z)" disabled={!out()?.undo} onClick={C.undo}><Icon n="undo" /></button>
        <button title="Redo (Ctrl+Y)" disabled={!out()?.redo} onClick={C.redo}><Icon n="redo" /></button>
        <button title="Print (Ctrl+P)" onClick={C.print}><Icon n="print" /></button>
      </div>
      <h1 class="title">{out() ? `${out()!.sheet.name}${out()!.dirty ? " •" : ""} — Datum Calc` : "Datum Calc"}</h1>
      <button class="search" onClick={palette} title="Tell me what you want to do (Alt+Q)"><Icon n="search" /><span>Tell me what you want to do</span><kbd>Ctrl+K</kbd></button>
      <Show when={p.update}><button class="upd" onClick={() => setBackstage("about")}>Update {p.update} available</button></Show>
      <button class="theme" title="Theme: Auto follows Windows" onClick={() => setTheme(theme() === "auto" ? "light" : theme() === "light" ? "dark" : "auto")}>Theme · {theme()}</button>
    </div>
    <nav class="tabs" aria-label="Ribbon tabs" onClick={e => { if (ribbonMin() && tabBtn(e)) { document.documentElement.style.setProperty("--ribtop", `${e.currentTarget.getBoundingClientRect().bottom}px`); setPeek(true); } }} onDblClick={e => { if (tabBtn(e)) toggleRibbon(); }}>
      <button class="file" onClick={() => setBackstage("home")}>File</button>
      <For each={[["home", "Home"], ["insert", "Insert"], ["math", "Math"], ["eng", "Engineering"], ["units", "Units"], ["check", "Check"], ["view", "View"], ["help", "Help"]]}>{([k, l]) =>
        <button classList={{ on: tab() === k }} aria-current={tab() === k ? "true" : undefined} aria-controls="ribbon" onClick={() => setTab(k)}>{l}</button>}</For>
      <Show when={selId() > 0}><div class="ctxgrp"><small>Region Tools</small><button classList={{ on: tab() === "format" }} aria-current={tab() === "format" ? "true" : undefined} aria-controls="ribbon" onClick={() => setTab("format")}>Format</button></div></Show>
      <button class="ribmin" title={ribbonMin() ? "Pin the ribbon (Ctrl+F1)" : "Collapse the ribbon to its tab names, for more room (Ctrl+F1)"} aria-label={ribbonMin() ? "Pin the ribbon" : "Collapse the ribbon"} onClick={toggleRibbon}><svg viewBox="0 0 12 12" width="12" height="12"><path d={ribbonMin() ? "M2 4.5 6 8.5 10 4.5" : "M2 7.5 6 3.5 10 7.5"} fill="none" stroke="currentColor" stroke-width="1.8" /></svg></button>
    </nav>
  </header>
);

/** Fits the ribbon to the window instead of scrolling sideways: tighter spacing, then whole groups fold from the right
 *  into a button with the group's name, its commands named below it (never a row of icons without names). */
const fitRibbon = (el: HTMLElement) => {
  const fit = () => {
    closeFold();
    const gs = [...el.querySelectorAll<HTMLElement>(":scope > .grp")];
    el.dataset.fit = "0"; gs.forEach(g => delete g.dataset.fit);
    const over = () => el.scrollWidth > el.clientWidth + 1;
    if (!over()) return;
    el.dataset.fit = "1";
    for (let i = gs.length - 1; i >= 0 && over(); i--) gs[i].dataset.fit = "4";
  };
  new ResizeObserver(fit).observe(el);
  new MutationObserver(() => requestAnimationFrame(fit)).observe(el, { childList: true, subtree: false });
};

const STYLES: [string, string][] = [["", "Normal"], ["input", "Input (highlighted)"], ["heading", "Heading"], ["ref", "Reference"], ["note", "Note"], ["scope", "Scope and Limits"]];
const SICON: Record<string, string> = { "": "normal", input: "input", heading: "heading", ref: "ref", note: "note", scope: "note" };
const sel = () => out()?.sheet.regions.find(r => r.id === selId());
/** Lock or unlock every region in one step (0.2.31). */
const lockAll = async (on: boolean) => {
  const ids = (out()?.sheet.regions ?? []).filter(r => !!r.lock !== on).map(r => r.id), n = ids.length;
  if (n && await lockRegions(ids, on)) toast(`${on ? "Locked" : "Unlocked"} ${n} region${n > 1 ? "s" : ""}.`, true);
};
const setStyle = (s: string) => { const r = sel(); if (r) act({ Set: { id: r.id, field: "style", value: s } }); };

const TAB_NAMES: Record<string, string> = { home: "Home", insert: "Insert", math: "Math", eng: "Engineering", units: "Units", check: "Check", view: "View", help: "Help", format: "Format" };
export const Ribbon = () => (
  <section class="ribbon" id="ribbon" aria-label={`${TAB_NAMES[tab()] ?? "Ribbon"} commands`} classList={{ min: ribbonMin(), peek: ribbonMin() && peek() }} ref={fitRibbon} onClick={e => { if (peek() && (e.target as Element).closest("button:not(.gfold)")) setPeek(false); }}>
    <Show when={tab() === "home"}>
      <G l="Clipboard" h="clipboard"><B big i="paste" l="Paste" run={() => C.paste()} /><S_><B i="copy" l="Copy" run={C.copy} /><B i="cut" l="Cut" run={() => C.copy().then(C.del)} /><B i="copyres" l="Copy Result" run={C.copyResult} /></S_></G>
      <G l="Regions" h="regions"><B big i="math" l="Math" title="New math region (Ctrl+M)" run={() => C.insert("math")} /><B big i="text" l="Text" title="New text region (Ctrl+T)" run={() => C.insert("text")} /><B big i="check" l="Check" run={() => C.insert("check")} /></G>
      <G l="Arrange" h="arrange"><S_><B i="up" l="Move Up" run={() => C.move(true)} /><B i="down" l="Move Down" run={() => C.move(false)} /><B i="del" l="Delete" run={C.del} /></S_><S_><B i="dup" l="Duplicate" title="Duplicate the region (Ctrl+D)" run={C.duplicate} /><B i="insabove" l="Insert Above" title="New math region above (Ctrl+Shift+M)" run={C.insertAbove} /></S_></G>
      <G l="Sheet" h="sheetset"><B big i="title" l="Title Block" run={() => D.titleBlock()} /><S_><B i="si" l="SI units" on={out()?.sheet.units === "SI"} run={() => C.units("SI")} /><B i="us" l="US units" on={out()?.sheet.units === "US"} run={() => C.units("US")} /></S_></G>
      <G l="Print" h="print"><B big i="print" l="Print / PDF" run={C.print} /></G>
    </Show>
    <Show when={tab() === "insert"}>
      <G l="Regions" h="insert"><B big i="math" l="Math" run={() => C.insert("math")} /><B big i="text" l="Text" run={() => C.insert("text")} /><B big i="check" l="Check" run={() => C.insert("check")} /><B big i="solve" l="Solve" run={() => C.insert("solve")} /><B big i="plot" l="Plot" run={() => C.insert("plot")} /><B i="plot" l="Contour" title="contour z for x in a .. b, y in c .. d: a value over two inputs, coloured, with lines at round levels" run={() => C.insert("plot", "contour x^2 + y^2 for x in -2 .. 2, y in -2 .. 2")} /><B i="input" l="Slider" on={!!sel()?.data?.slider} title="A slider on the selected input line, such as Q = 120 m^3/h: drag it and the whole sheet follows" run={() => { const r = sel(); if (r) act({ Slider: { id: r.id, on: !r.data?.slider } }); }} /><B big i="table" l="Table" run={() => C.insert("table")} /><B i="csv" l="From File" title="A table from a workbook (.xlsx), a CSV or a text file: a heading row such as Q (m3/h) gives each column its name and unit" run={() => C.importTable()} /><B big i="mat" l="Material" title="Properties of a material from the library: density, modulus, strength, conductivity …" run={() => C.insert("material")} /><B big i="prog" l="Program" title="A small program: if, else, for and while over several lines, or a function that returns a value" run={() => C.insert("program")} /><B big i="image" l="Picture" run={() => C.picture()} />
        <S_><B i="heading" l="Heading" run={() => C.insert("text").then(() => setStyle("heading"))} /><B i="ref" l="Reference" run={() => C.insert("text", "Ref: ").then(() => setStyle("ref"))} /><B i="input" l="Input" run={() => C.insert("math").then(() => setStyle("input"))} /></S_></G>
    </Show>
    <Show when={tab() === "math"}>
      <G l="Regions" h="insert"><B big i="math" l="Math" title="New math region (Ctrl+M)" run={() => C.insert("math")} /><B big i="solve" l="Solve" run={() => C.insert("solve")} /><B big i="plot" l="Plot" run={() => C.insert("plot")} /><B big i="prog" l="Program" title="A small program: if, else, for and while over several lines, or a function that returns a value" run={() => C.insert("program")} /></G>
      <G l="Type" h="symbols"><B big i="sym" l="Symbols" title="Operators, Greek letters, complex numbers and constants, in the pane at the left" on={pane() === "symbols"} run={() => togglePane("symbols", true)} /><B big i="fx" l="Functions" title="Every function by field, in the pane at the left" on={pane() === "functions"} run={() => togglePane("functions", true)} /><B big i="ruler" l="Units" title="Units by kind, in the pane at the left" on={pane() === "units"} run={() => togglePane("units", true)} /></G>
      <G l="Calculus" h="calculus"><S_><T l="Integral" t="integral(|, x, , )" title="integral(f, x, a, b): the integral of f in x from a to b, with units" /><T l="Derivative" t="derivative(|, x, )" title="derivative(f, x, x0): the derivative at x0; a fourth value for the 2nd, 3rd or 4th" /><T l="Polynomial Roots" t="polyroots([|])" title="polyroots([v0, v1, v2 …]): the roots of v0 + v1·x + v2·x² + …" /></S_></G>
      <G l="Optimise" h="calculus"><S_><T line l="Minimize" t="minimize | for x in 0 .. 10" title="minimize f for x in a .. b over a range, or for x = 1 m, y = 2 m from guesses, with g <= 10 kN after it for constraints" /><T line l="Maximize" t="maximize | for x in 0 .. 10" title="maximize f for x in a .. b, or from guesses with constraints" /><T line l="Fit to Data" t="fit f(x) = a*x + b to |, " title="fit f(x) = model to xs, ys: the model's parameters by least squares, with units" /></S_></G>
      <G l="Curves and Matrices" h="numeric"><S_><T l="Spline" t="spline(|, xs, ys)" title="spline(x, xs, ys): a smooth curve through the points, at x (pchip(x, xs, ys) keeps their shape, without overshoot)" /><T l="Grid Value" t="interp2(|, y, xs, ys, Z)" title="interp2(x, y, xs, ys, Z): a value from a grid, Z with a row per y and a column per x" /><T l="Eigenvalues" t="eig(|)" title="eig(A), or eig(K, M) for natural frequencies: ω = sqrt(eig(K, M)); eigvecs gives the mode shapes" /></S_></G>
      <G l="Statistics" h="stats"><S_><T l="Median" t="median(|)" title="median(v), var(v), std(v) and quantile(v, 0.95) of measured values, with their units" /><T l="Normal" t="normcdf(|, μ, σ)" title="normcdf(x, μ, σ) the probability below x; norminv(p, μ, σ) the value with p below it; tinv(0.975, n − 1) for a confidence interval" /><T line l="Parameter Study" t="study | for x in 0 .. 10" title="study P, eta for Q in 50 m^3/h .. 150 m^3/h: the lines above worked out again for each Q, the results in a table" /></S_></G>
      <G l="Algebra" h="algebra"><S_><T l="Simplify" t="simplify(|)" title="In lowest terms: simplify((x^2 - 1)/(x - 1)) → x + 1" /><T l="Expand" t="expand(|)" title="Multiplied out: expand((x + 1)^2) → x² + 2x + 1" /><T l="Factor" t="factor(|)" title="As a product: factor(x^2 - 1) → (x + 1)(x − 1)" /></S_></G>
    </Show>
    <Show when={tab() === "eng"}>
      <G l="Library" h="props"><B big i="mat" l="Material" title="Properties of a material from the library: density, modulus, strength, conductivity …" run={() => C.insert("material")} /><B big i="fx" l="All Functions" title="Every function by field, with a search, in the pane at the left" on={pane() === "functions"} run={() => togglePane("functions", true)} /></G>
      <G l="Functions by Field" h="functions"><S_><F g="Water, steam and gases" l="Properties" /><F g="Flow" l="Flow" /><F g="Heat" l="Heat" /></S_><S_><F g="Electrical" l="Electrical" /><F g="Mechanical" l="Mechanical" /><F g="HVAC" l="HVAC" /></S_><S_><F g="Signals" l="Signals" /><F g="Dynamics" l="Dynamics" /><T line l="Differential Equation" t="ode x' = | for t in 0 s .. 10 s from x = " title="A differential equation in time: ode x' = -x/tau for t in 0 s .. 10 s from x = 1 m; x(t) can then be used and plotted" /></S_></G>
    </Show>
    <Show when={tab() === "units"}>
      <G l="Unit System" h="units"><B big i="si" l="SI" on={out()?.sheet.units === "SI"} run={() => C.units("SI")} /><B big i="us" l="US" on={out()?.sheet.units === "US"} run={() => C.units("US")} /></G>
      <G l="Insert Unit" h="units"><B big i="ruler" l="Unit" dd={e => openMenu(e, unitMenu())} /><B big i="list" l="All Units" title="Units by kind, with a search, in the pane at the left" on={pane() === "units"} run={() => togglePane("units", true)} /></G><G l="Show" h="results"><B big i="ruler" l="Preferred Units" title="The unit each kind of quantity is shown in, such as bar for pressures and g for accelerations" run={() => D.preferredUnits()} /></G>
    </Show>
    <Show when={tab() === "check"}>
      <G l="Checks" h="checks"><B big i="check" l="New Check" run={() => C.insert("check")} /><B big i="report" l="All Checks" title="Every check with its utilisation, failures first, in the pane at the left" on={pane() === "checks"} run={() => togglePane("checks", true)} /></G><G l="Lock" h="lock"><S_><B i="lock" l="Lock All" title="Lock every region against changes, once the calculation is checked" run={() => lockAll(true)} /><B i="lock" l="Unlock All" run={() => lockAll(false)} /></S_></G>
    </Show>
    <Show when={tab() === "view"}>
      <G l="Zoom" h="zoom"><B big i="zin" l="Zoom In" run={C.zoomIn} /><B big i="zout" l="Zoom Out" run={C.zoomOut} /><S_><B i="fit" l="100 %" run={() => setZoom(100)} /><span class="muted zoomv">{zoom()} %</span></S_></G>
      <G l="Figures" h="figures"><div class="keys2 figs"><For each={[3, 4, 5, 6]}>{n => <button class="rb key" classList={{ on: out()?.sheet.digits === n }} title={`${n} significant figures`} onClick={() => C.figures(n)}>{n}</button>}</For></div></G>
      <G l="Show" h="show"><B big i="vars" l="Variables" on={pane() === "vars"} run={C.vars} /><B big i="steps" l="Steps" title="The calculation in order, in the pane at the left (Ctrl+B shows or hides the pane)" on={pane() === "steps"} run={() => togglePane("steps")} /><B big i="numbers" l="Numbers" title="Show each equation again with its numbers put in (also printed)" on={!!out()?.sheet.subst} run={() => act({ SheetSet: { field: "subst", value: !out()?.sheet.subst } })} /><B big i="polar" l="Polar" title="Show complex values as magnitude and angle (5∠53.13°) instead of 3 + 4j" on={!!out()?.sheet.polar} run={() => act({ SheetSet: { field: "polar", value: !out()?.sheet.polar } })} /><B big i="frac" l="Fractions" title="Show results that are fractions as fractions (1/3, not 0.3333), and whole numbers in full" on={!!out()?.sheet.exact} run={() => act({ SheetSet: { field: "exact", value: !out()?.sheet.exact } })} /></G>
      <G l="Theme" h="theme"><S_><For each={[["auto", "Auto"], ["light", "Light"], ["dark", "Dark"]]}>{([k, l]) => <B i="theme" l={l} on={theme() === k} run={() => setTheme(k)} />}</For></S_></G>
    </Show>
    <Show when={tab() === "format" && sel()}>
      <G l="Region Style" h="regions"><S_><For each={STYLES.slice(0, 3)}>{([k, l]) => <B i={SICON[k] ?? "style"} l={l} on={(sel()?.style ?? "") === k} run={() => setStyle(k)} />}</For></S_><S_><For each={STYLES.slice(3)}>{([k, l]) => <B i={SICON[k] ?? "style"} l={l} on={(sel()?.style ?? "") === k} run={() => setStyle(k)} />}</For></S_>
        <S_><B i="hideprint" l="Hide in Print" on={!!sel()?.hide} title="Keep the selected region out of print and exports; it is still worked out" run={() => { const r = sel(); if (r) act({ Set: { id: r.id, field: "hide", value: !r.hide } }); }} /><B i="lock" l="Lock" on={!!sel()?.lock} title="Lock the selected region against changes: it cannot be edited, moved or deleted until it is unlocked" run={() => { const r = sel(); if (r) lockRegions([r.id], !r.lock); }} />
        <B i="fold" l="Fold Section" on={!!sel()?.fold} title="Fold away the regions under the selected heading on the screen (they still print)" run={() => { const r = sel(); if (!r) return; if (r.kind === "text" && (r.style === "heading" || r.style === "subheading")) act({ Set: { id: r.id, field: "fold", value: !r.fold } }); else toast("Only a heading or subheading folds its section: select one, or make this region a heading first."); }} /></S_></G>
      <Show when={sel()?.kind === "image"}><G l="Picture" h="regions"><B big i="image" l="Change" run={() => pickPicture(selId())} /><S_><For each={[25, 50, 75, 100]}>{w => <B i="pct" l={`${w} %`} on={(sel()?.data?.width ?? 60) === w} run={() => act({ Set: { id: selId(), field: "data", value: { ...(sel()?.data ?? {}), width: w } } })} />}</For></S_></G></Show>
      <G l="Kind" h="regions"><S_><For each={[["math", "Math"], ["text", "Text"], ["check", "Check"], ["solve", "Solve"], ["plot", "Plot"]] as const}>{([k, l]) => <B i={k} l={l} on={sel()?.kind === k} run={() => act({ Set: { id: selId(), field: "kind", value: k } })} />}</For></S_></G>
      <G l="Arrange" h="arrange"><S_><B i="up" l="Move Up" run={() => C.move(true)} /><B i="down" l="Move Down" run={() => C.move(false)} /><B i="del" l="Delete" run={C.del} /></S_></G>
    </Show>
    <Show when={tab() === "help"}>
      <G l="Learn"><B big i="start" l="Getting Started" title="Open the Getting Started sheet; the ▾ shows a short summary" run={() => C.pack("getting-started")} dd={e => openMenu(e, [{ label: "Open the Getting Started sheet", run: () => C.pack("getting-started") }, { label: "Summary…", run: () => D.gettingStarted() }])} /><B big i="book" l="Glossary" title="What units, checks, utilisation and other terms mean" run={() => D.glossary()} /><B big i="help" l="What Is This Tool?" title="Every tool explained: click a ? beside a tool, or pick one here" dd={e => openMenu(e, Object.entries(HELP).map(([k, h]) => ({ label: h.t, run: () => helpCard(k) })))} /><B big i="keys" l="Shortcuts" run={() => D.shortcuts()} /><B big i="search" l="Tell Me" run={palette} /></G>
      <G l="Datum Calc on GitHub"><B big i="github" l="GitHub" title="The project and its code" run={() => C.github()} /><B big i="tag" l="Releases" title="Every version and its change log" run={() => C.github("/releases")} /><B big i="bug" l="Report an Issue" run={() => C.github("/issues/new")} /></G>
      <G l="Updates"><B big i="upd" l="Check for Updates" run={() => setBackstage("about")} /></G>
    </Show>
  </section>
);
