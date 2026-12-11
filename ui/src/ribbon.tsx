// Title bar, quick access toolbar, Tell Me and the ribbon.
import { For, Show, JSX, createSignal, createMemo, onMount } from "solid-js";
import { out, tab, setTab, setBackstage, openMenu, openDialog, closeDialog, theme, setTheme, selId, zoom, setZoom, act, varsPanel, toast, kept } from "./store";
import { C, ALL_CMDS, typeText } from "./cmds";
import * as D from "./dialogs";
import { Icon } from "./ui";
import { Help, helpCard, HELP } from "./help";
import { pickPicture } from "./sheet";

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
    g.classList.add("open");
    items.style.left = `${Math.max(4, Math.min(r.left, innerWidth - items.offsetWidth - 8))}px`;
    items.style.top = `${r.bottom + 2}px`;
    const off = () => { g.classList.remove("open"); removeEventListener("mousedown", close, true); closeFold = () => {}; };
    const close = (ev: MouseEvent) => { const t = ev.target as Node; if (!items.contains(t) && !btn.contains(t)) off(); };
    addEventListener("mousedown", close, true);
    closeFold = off;
  };
  const ran = (e: MouseEvent) => { if (g.classList.contains("open") && (e.target as Element).closest("button") && !(e.target as Element).closest(".split, .bot")) setTimeout(() => closeFold(), 0); };
  return <div class="grp" ref={g}><div class="items" onClick={ran}>{p.children}</div><button class="gfold" title={p.l} aria-haspopup="true" onClick={open}><span>{p.l}</span> ▾</button><div class="cap">{p.l}{p.h && <Help k={p.h} />}</div></div>;
};
const S_ = (p: { children: JSX.Element }) => <div class="stack">{p.children}</div>;
/** A small key that types text into the region being edited. */
const K = (p: { t: string; ins?: string; back?: number; title?: string }) => <button class="rb key" title={p.title ?? `Type ${p.ins ?? p.t}`} onMouseDown={e => e.preventDefault()} onClick={() => typeText(p.ins ?? p.t, p.back)}>{p.t}</button>;

const GREEK: [string, string][] = [["α", "alpha"], ["β", "beta"], ["γ", "gamma"], ["δ", "delta"], ["Δ", "Delta"], ["ε", "epsilon"], ["η", "eta"], ["θ", "theta"], ["λ", "lambda"], ["μ", "mu"], ["ν", "nu"], ["π", "pi"], ["ρ", "rho"], ["σ", "sigma"], ["τ", "tau"], ["φ", "phi"], ["ω", "omega"], ["Ω", "Omega"]];
const FUNCS: [string, string][] = [["sqrt", "sqrt()"], ["sin", "sin()"], ["cos", "cos()"], ["tan", "tan()"], ["ln", "ln()"], ["log", "log()"], ["exp", "exp()"], ["abs", "abs()"], ["min", "min(, )"], ["max", "max(, )"], ["round", "round(, 2)"], ["if", "if(, , )"]];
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
  onMount(() => input.focus());
  return (
    <div class="ov top" onMouseDown={e => e.target === e.currentTarget && closeDialog()}>
      <div class="pal">
        <input ref={input} placeholder="Tell me what you want to do" value={q()} onInput={e => { setQ(e.currentTarget.value); setK(0); }}
          onKeyDown={e => { if (e.key === "ArrowDown") { e.preventDefault(); setK(Math.min(list().length - 1, k() + 1)); } else if (e.key === "ArrowUp") { e.preventDefault(); setK(Math.max(0, k() - 1)); } else if (e.key === "Enter") { e.preventDefault(); go(k()); } else if (e.key === "Escape") closeDialog(); }} />
        <div class="pl"><For each={list()}>{(c, i) => <button classList={{ on: i() === k() }} onMouseEnter={() => setK(i())} onClick={() => go(i())}><span>{c[0]}</span>{c[2] && <kbd>{c[2]}</kbd>}</button>}</For></div>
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
      <div class="title">{out() ? `${out()!.sheet.name}${out()!.dirty ? " •" : ""} — Datum Calc` : "Datum Calc"}</div>
      <button class="search" onClick={palette} title="Tell me what you want to do (Alt+Q)"><Icon n="search" /><span>Tell me what you want to do</span><kbd>Ctrl+K</kbd></button>
      <Show when={p.update}><button class="upd" onClick={() => setBackstage("about")}>Update {p.update} available</button></Show>
      <button class="theme" title="Theme: Auto follows Windows" onClick={() => setTheme(theme() === "auto" ? "light" : theme() === "light" ? "dark" : "auto")}>Theme · {theme()}</button>
    </div>
    <nav class="tabs" onClick={e => { if (ribbonMin() && tabBtn(e)) { document.documentElement.style.setProperty("--ribtop", `${e.currentTarget.getBoundingClientRect().bottom}px`); setPeek(true); } }} onDblClick={e => { if (tabBtn(e)) toggleRibbon(); }}>
      <button class="file" onClick={() => setBackstage("home")}>File</button>
      <For each={[["home", "Home"], ["insert", "Insert"], ["math", "Math"], ["eng", "Engineering"], ["units", "Units"], ["check", "Check"], ["view", "View"], ["help", "Help"]]}>{([k, l]) =>
        <button classList={{ on: tab() === k }} onClick={() => setTab(k)}>{l}</button>}</For>
      <Show when={selId() > 0}><div class="ctxgrp"><small>Region Tools</small><button classList={{ on: tab() === "format" }} onClick={() => setTab("format")}>Format</button></div></Show>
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

const STYLES: [string, string][] = [["", "Normal"], ["input", "Input (highlighted)"], ["heading", "Heading"], ["ref", "Reference"], ["note", "Note"]];
const SICON: Record<string, string> = { "": "normal", input: "input", heading: "heading", ref: "ref", note: "note" };
const sel = () => out()?.sheet.regions.find(r => r.id === selId());
const setStyle = (s: string) => { const r = sel(); if (r) act({ Set: { id: r.id, field: "style", value: s } }); };

export const Ribbon = () => (
  <section class="ribbon" classList={{ min: ribbonMin(), peek: ribbonMin() && peek() }} ref={fitRibbon} onClick={e => { if (peek() && (e.target as Element).closest("button:not(.gfold)")) setPeek(false); }}>
    <Show when={tab() === "home"}>
      <G l="Clipboard" h="clipboard"><B big i="paste" l="Paste" run={() => C.paste()} /><S_><B i="copy" l="Copy" run={C.copy} /><B i="cut" l="Cut" run={() => C.copy().then(C.del)} /><B i="copyres" l="Copy Result" run={C.copyResult} /></S_></G>
      <G l="Regions" h="regions"><B big i="math" l="Math" title="New math region (Ctrl+M)" run={() => C.insert("math")} /><B big i="text" l="Text" title="New text region (Ctrl+T)" run={() => C.insert("text")} /><B big i="check" l="Check" run={() => C.insert("check")} /></G>
      <G l="Arrange" h="arrange"><S_><B i="up" l="Move Up" run={() => C.move(true)} /><B i="down" l="Move Down" run={() => C.move(false)} /><B i="del" l="Delete" run={C.del} /></S_><S_><B i="dup" l="Duplicate" title="Duplicate the region (Ctrl+D)" run={C.duplicate} /><B i="insabove" l="Insert Above" title="New math region above (Ctrl+Shift+M)" run={C.insertAbove} /></S_></G>
      <G l="Sheet" h="sheetset"><B big i="title" l="Title Block" run={() => D.titleBlock()} /><S_><B i="si" l="SI units" on={out()?.sheet.units === "SI"} run={() => C.units("SI")} /><B i="us" l="US units" on={out()?.sheet.units === "US"} run={() => C.units("US")} /></S_></G>
      <G l="Print" h="print"><B big i="print" l="Print / PDF" run={C.print} /></G>
    </Show>
    <Show when={tab() === "insert"}>
      <G l="Regions" h="insert"><B big i="math" l="Math" run={() => C.insert("math")} /><B big i="text" l="Text" run={() => C.insert("text")} /><B big i="check" l="Check" run={() => C.insert("check")} /><B big i="solve" l="Solve" run={() => C.insert("solve")} /><B big i="plot" l="Plot" run={() => C.insert("plot")} /><B big i="table" l="Table" run={() => C.insert("table")} /><B i="csv" l="From CSV" title="A table from a CSV or text file: a heading row such as Q (m3/h) gives each column its name and unit" run={() => C.importTable()} /><B big i="mat" l="Material" title="Properties of a material from the library: density, modulus, strength, conductivity …" run={() => C.insert("material")} /><B big i="prog" l="Program" title="A small program: if, else, for and while over several lines, or a function that returns a value" run={() => C.insert("program")} /><B big i="image" l="Picture" run={() => C.picture()} />
        <S_><B i="heading" l="Heading" run={() => C.insert("text").then(() => setStyle("heading"))} /><B i="ref" l="Reference" run={() => C.insert("text", "Ref: ").then(() => setStyle("ref"))} /><B i="input" l="Input" run={() => C.insert("math").then(() => setStyle("input"))} /></S_></G>
    </Show>
    <Show when={tab() === "math"}>
      <G l="Operators" h="symbols"><div class="keys2"><K t="+" ins=" + " /><K t="−" ins=" - " /><K t="×" ins="*" /><K t="÷" ins="/" /><K t="xⁿ" ins="^" /><K t="√" ins="sqrt()" back={1} /><K t="( )" ins="()" back={1} /><K t="=" ins=" = " /><K t="≤" ins=" <= " /><K t="≥" ins=" >= " /><K t="x₁" ins="_" title="Subscript: type an underscore, then the subscript" /><K t=".." ins=" .. " title="A range: x = 0, 0.1 .. 10" /></div></G>
      <G l="Calculus" h="calculus"><div class="keys2"><K t="∫" ins="integral(, x, , )" back={9} title="integral(f, x, a, b): the integral of f in x from a to b, with units" /><K t="d/dx" ins="derivative(, x, )" back={6} title="derivative(f, x, x0): the derivative at x0; a fourth value for the 2nd, 3rd or 4th" /><K t="roots" ins="polyroots([])" back={2} title="polyroots([v0, v1, v2 …]): the roots of v0 + v1·x + v2·x² + …" /><K t="min" ins="minimize  for x = " back={9} title="minimize f for x in a .. b over a range, or for x = 1 m, y = 2 m from guesses, with g <= 10 kN, h = 2 m after it for constraints: the variables at the least value" /><K t="max" ins="maximize  for x = " back={9} title="maximize f for x in a .. b, or from guesses with constraints: the variables at the greatest value" /></div></G>
      <G l="Algebra" h="algebra"><div class="keys2"><K t="simplify" ins="simplify()" back={1} title="In lowest terms: simplify((x^2 - 1)/(x - 1)) → x + 1" /><K t="expand" ins="expand()" back={1} title="Multiplied out: expand((x + 1)^2) → x² + 2x + 1" /><K t="factor" ins="factor()" back={1} title="As a product: factor(x^2 - 1) → (x + 1)(x − 1)" /></div></G>
      <G l="Complex" h="functions"><div class="keys2"><K t="j" ins="j" title="The imaginary unit: 4j, R + j*omega*L" /><K t="∠" ins="∠" title="Magnitude and angle: 230 V∠-30° (or type /_)" /><K t="|z|" ins="abs()" back={1} title="Magnitude" /><K t="arg" ins="arg()" back={1} title="Angle" /><K t="z̄" ins="conj()" back={1} title="Conjugate" /><K t="∥" ins="par(, )" back={3} title="In parallel: par(Z1, Z2)" /><K t="dB" ins="db()" back={1} title="Decibels of a ratio: 20·log₁₀|x|" /></div></G>
      <G l="Greek" h="symbols"><div class="keys2"><For each={GREEK}>{([g, n]) => <K t={g} ins={n} title={`${n} (type “${n}”)`} />}</For></div></G>
      <G l="Functions" h="functions"><div class="keys2 wide"><For each={FUNCS}>{([n, ins]) => <K t={n} ins={ins} back={ins.length - ins.indexOf("(") - 1} />}</For></div><B big i="list" l="All Functions" run={() => D.unitsList("functions")} /></G>
    </Show>
    <Show when={tab() === "eng"}>
      <G l="Properties" h="props"><div class="keys2"><K t="water" ins="water_h(, )" back={3} title="Water and steam (IAPWS-IF97): water_h(180 °C, 10 bar); also water_rho, water_s, water_cp, water_mu, water_k, water_Pr, water_T(p, h), water_x(p, h), water_Tsat(p), water_psat(T)" /><K t="steam" ins="water_T(, )" back={3} title="From a pressure and an enthalpy or entropy: water_T(0.1 bar, h), water_x(0.1 bar, h), water_h(p, s) for an expansion" /><K t="ode" ins="ode x' =  for t in 0 s .. 10 s from x = " back={34} title="A differential equation in time: ode x' = -x/tau for t in 0 s .. 10 s from x = 1 m; x(t) can then be used and plotted" /><K t="gas" ins="gas_cp(air, )" back={1} title="Gases as ideal gases: gas_cp(air, T), gas_rho(air, T, p), gas_mu, gas_k, gas_Pr, gas_gamma, gas_h; air, N2, O2, Ar, CO2, H2, He, CH4" /></div></G>
      <G l="Dynamics" h="dynamics"><div class="keys2"><K t="G(s)" ins="G(s) = 1/(s + 1)" title="A transfer function of s, made of sums, products, quotients and powers of s: G(s) = K/(tau*s + 1); values with units go on lines of their own above" /><K t="step" ins="step(G, )" back={1} title="The response to a unit step at a time: step(G, 2 s); plot step(G, t) for t in 0 s .. 5 s" /><K t="poles" ins="poles()" back={1} title="Poles of a transfer function, in rad/s: poles(G); also zeros(G), dcgain(G), wn(G), zeta(G)" /><K t="OS" ins="overshoot()" back={1} title="The step response's overshoot; also risetime(G), settling(G), peaktime(G)" /><K t="PM" ins="pm()" back={1} title="Phase margin of a loop gain L(s) = C(s)*P(s); also gm(L), wgc(L), wpc(L)" /></div></G>
      <G l="Flow" h="flow"><div class="keys2"><K t="Δp pipe" ins="pipe_dp(, , , , , )" back={11} title="pipe_dp(Q, D, L, ε, ρ, μ): Pressure drop of a flow in a straight pipe (Darcy–Weisbach, Colebrook); pipe_q(Δp, …) the flow for a drop; fhead(Q, D, L, ε, ν) the head" /><K t="f" ins="fdarcy(, )" back={3} title="Darcy friction factor: fdarcy(Re, ε/D)" /><K t="ns" ins="ns(, , )" back={5} title="Pump specific speed, dimensionless: ns(Q, H, n); nss(Q, NPSHr, n) for suction" /><K t="orifice" ins="orifice_m(, , , , )" back={9} title="orifice_m(d, D, Δp, ρ, μ): Mass flow through an orifice plate with flange tappings (ISO 5167-2); orifice_C and orifice_eps alone" /><K t="a wave" ins="wavespeed(, , , , )" back={9} title="wavespeed(K, ρ, D, e, E): Speed of a pressure wave in a pipe, for water hammer: Δp = ρ·a·Δv" /></div></G>
      <G l="Heat" h="heat"><div class="keys2"><K t="LMTD" ins="lmtd(, )" back={3} title="Log-mean temperature difference of the two end differences; lmtd_F(T₁, T₂, t₁, t₂) the correction for one shell pass" /><K t="ε-NTU" ins="eff_counter(, )" back={3} title="Effectiveness: eff_counter, eff_parallel, eff_shell, eff_cross (NTU, Cr); ntu_counter and ntu_shell the other way" /><K t="Nu tube" ins="nu_gnielinski(, )" back={3} title="Nusselt number in a tube: nu_gnielinski(Re, Pr), nu_dittus(Re, Pr)" /><K t="Nu free" ins="nu_vplate(, )" back={3} title="Natural convection: nu_vplate(Ra, Pr), nu_hcyl(Ra, Pr); a cylinder in crossflow: nu_cyl(Re, Pr)" /><K t="erf" ins="erf()" back={1} title="Error function for transient conduction; erfc(x) = 1 − erf(x)" /></div></G>
      <G l="Electrical" h="electrical"><div class="keys2"><K t="R cable" ins="r_cu(, , )" back={5} title="r_cu(L, A, T): resistance of a copper conductor at a temperature; r_al for aluminium" /><K t="ΔU" ins="vdrop3(, , , , )" back={9} title="vdrop3(I, L, R', X', pf): voltage drop of a three-phase circuit; vdrop1 single-phase" /><K t="Ik" ins="isc3(, )" back={3} title="isc3(U, Z): initial symmetrical short-circuit current (IEC 60909); ipeak(Ik, Z) the peak; z_tr(U, S, uk) a transformer's impedance" /><K t="seq" ins="symcomp(, , )" back={5} title="symcomp(Va, Vb, Vc): symmetrical components [zero, positive, negative]; phases(V0, V1, V2) back" /><K t="Q pf" ins="q_pfc(, , )" back={5} title="q_pfc(P, pf₁, pf₂): capacitors to raise the power factor; also s_min, l_line, c_line, n_sync" /></div></G>
      <G l="Mechanical" h="mechanical"><div class="keys2"><K t="σ vM" ins="vonmises(, , )" back={5} title="vonmises(σx, σy, τxy): von Mises stress; tresca and principal(σx, σy, τxy) too" /><K t="fatigue" ins="goodman(, , , )" back={7} title="goodman(σa, σm, Se, Sut): fatigue safety factor; gerber, soderberg" /><K t="Pcr" ins="buckling(, , , , , )" back={11} title="buckling(E, I, A, L, K, Sy): critical load of a column, Euler or Johnson" /><K t="L10" ins="l10_ball(, , )" back={5} title="l10_ball(C, P, n): bearing life in hours; l10_roller" /><K t="Lamé" ins="lame_hoop(, , , , )" back={9} title="lame_hoop(p_i, p_o, a, b, r): thick cylinder; lame_radial; press_fit(δ, d, d_i, d_o, E); lewis(Wt, F, m, N) for gear teeth" /></div></G>
      <G l="HVAC" h="hvac"><div class="keys2"><K t="W" ins="psy_w(, )" back={3} title="psy_w(T, RH): humidity ratio of moist air; psy_rh(T, W) back" /><K t="h air" ins="psy_h(, )" back={3} title="psy_h(T, W): enthalpy per kg of dry air; psy_t(h, W) the temperature back; psy_v and psy_rho" /><K t="T dew" ins="psy_dew()" back={1} title="psy_dew(W): dew point; psy_wb(T, W) the wet bulb" /><K t="p_ws" ins="psy_pws()" back={1} title="psy_pws(T): saturation pressure over water or ice" /><K t="D duct" ins="deq_rect(, )" back={3} title="deq_rect(a, b): equivalent diameter of a rectangular duct" /></div></G>
      <G l="Signals" h="signals"><div class="keys2"><K t="spectrum" ins="spectrum()" back={1} title="Amplitude of each frequency in a sampled signal, in its units; freqs(x, fs) gives the frequencies, fpeak(x, fs) the dominant one" /><K t="rms" ins="rms()" back={1} title="Root mean square of a signal; also std(x)" /><K t="THD" ins="thd(, , )" back={5} title="Total harmonic distortion: thd(i, f_s, 50 Hz), the harmonics over the fundamental" /><K t="filter" ins="lowpass(, , )" back={5} title="Butterworth filter: lowpass(x, f_s, 100 Hz) or highpass(x, f_s, fc, order); filter(b, a, x) for any difference equation; movmean(x, n)" /><K t="∫ dt" ins="trapz(, )" back={3} title="Integral of samples by the trapezoidal rule: trapz(P, t) is an energy" /></div></G>
    </Show>
    <Show when={tab() === "units"}>
      <G l="Unit System" h="units"><B big i="si" l="SI" on={out()?.sheet.units === "SI"} run={() => C.units("SI")} /><B big i="us" l="US" on={out()?.sheet.units === "US"} run={() => C.units("US")} /></G>
      <G l="Insert Unit" h="units"><B big i="ruler" l="Unit" dd={e => openMenu(e, unitMenu())} /><B big i="list" l="All Units" run={() => D.unitsList()} /><div class="keys2"><For each={["m", "mm", "kg", "s", "N", "kN", "Pa", "MPa", "bar", "W", "kW", "°C", "K"]}>{u => <K t={u} ins={` ${u}`} />}</For></div></G>
    </Show>
    <Show when={tab() === "check"}>
      <G l="Checks" h="checks"><B big i="check" l="New Check" run={() => C.insert("check")} /><div class="keys2"><K t="≤" ins=" <= " /><K t="<" ins=" < " /><K t="≥" ins=" >= " /><K t=">" ins=" > " /></div></G>
    </Show>
    <Show when={tab() === "view"}>
      <G l="Zoom" h="zoom"><B big i="zin" l="Zoom In" run={C.zoomIn} /><B big i="zout" l="Zoom Out" run={C.zoomOut} /><S_><B i="fit" l="100 %" run={() => setZoom(100)} /><span class="muted zoomv">{zoom()} %</span></S_></G>
      <G l="Figures" h="figures"><div class="keys2 figs"><For each={[3, 4, 5, 6]}>{n => <button class="rb key" classList={{ on: out()?.sheet.digits === n }} title={`${n} significant figures`} onClick={() => C.figures(n)}>{n}</button>}</For></div></G>
      <G l="Show" h="show"><B big i="vars" l="Variables" on={varsPanel()} run={C.vars} /><B big i="numbers" l="Numbers" title="Show each equation again with its numbers put in (also printed)" on={!!out()?.sheet.subst} run={() => act({ SheetSet: { field: "subst", value: !out()?.sheet.subst } })} /><B big i="polar" l="Polar" title="Show complex values as magnitude and angle (5∠53.13°) instead of 3 + 4j" on={!!out()?.sheet.polar} run={() => act({ SheetSet: { field: "polar", value: !out()?.sheet.polar } })} /><B big i="frac" l="Fractions" title="Show results that are fractions as fractions (1/3, not 0.3333), and whole numbers in full" on={!!out()?.sheet.exact} run={() => act({ SheetSet: { field: "exact", value: !out()?.sheet.exact } })} /></G>
      <G l="Theme" h="theme"><S_><For each={[["auto", "Auto"], ["light", "Light"], ["dark", "Dark"]]}>{([k, l]) => <B i="theme" l={l} on={theme() === k} run={() => setTheme(k)} />}</For></S_></G>
    </Show>
    <Show when={tab() === "format" && sel()}>
      <G l="Region Style" h="regions"><S_><For each={STYLES.slice(0, 3)}>{([k, l]) => <B i={SICON[k] ?? "style"} l={l} on={(sel()?.style ?? "") === k} run={() => setStyle(k)} />}</For></S_><S_><For each={STYLES.slice(3)}>{([k, l]) => <B i={SICON[k] ?? "style"} l={l} on={(sel()?.style ?? "") === k} run={() => setStyle(k)} />}</For></S_>
        <S_><B i="hideprint" l="Hide in Print" on={!!sel()?.hide} title="Keep the selected region out of print and exports; it is still worked out" run={() => { const r = sel(); if (r) act({ Set: { id: r.id, field: "hide", value: !r.hide } }); }} />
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
