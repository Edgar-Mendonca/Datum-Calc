// The pane beside the sheet (0.2.24), as in Datum Flow and Mesh: the sidebar chooses what it shows. Steps lists the
// calculation in order (a click goes to the line), Variables and Checks read it, and Symbols, Functions and Units
// type into the selected line, so the ribbon keeps only commands.
import { ErrorBoundary, For, Show, JSX, createMemo, createResource, createSignal, createEffect, on } from "solid-js";
import { Lists, Region } from "./api";
import { out, S, call, pane, togglePane, paneW, setPaneW, narrow, selId, setSelId, setEditId, Pane } from "./store";
import { typeText } from "./cmds";
import { outs, Tex, Badge, ratio } from "./calc";
import { Help } from "./help";

/** The engine's lists of units, constants and functions (by field), read once. */
export const [lists] = createResource(() => call<Lists>("lists"));

const GREEK: Record<string, string> = { alpha: "α", beta: "β", gamma: "γ", delta: "δ", Delta: "Δ", epsilon: "ε", eta: "η", theta: "θ", lambda: "λ", mu: "μ", nu: "ν", pi: "π", rho: "ρ", sigma: "σ", tau: "τ", phi: "φ", omega: "ω", Omega: "Ω", zeta: "ζ", kappa: "κ", xi: "ξ", psi: "ψ", Phi: "Φ", Sigma: "Σ" };
/** A line as typed, made readable for a list: Greek names as letters, * as ·, <= as ≤, without its note. */
const pretty = (s: string) => s.split("\n")[0].replace(/\s#.*$/, "")
  .replace(/(^|[^A-Za-z0-9])([A-Za-z]+)(?=[^A-Za-z0-9]|$)/g, (m, a, w) => GREEK[w] ? a + GREEK[w] : m)
  .replace(/\^(-?\d+)(?![.\d])/g, (_, d: string) => [...d].map(c => "⁻⁰¹²³⁴⁵⁶⁷⁸⁹"["-0123456789".indexOf(c)]).join(""))
  .replace(/\*/g, "·").replace(/<=/g, "≤").replace(/>=/g, "≥").replace(/\s+/g, " ").trim();
/** A line read out to a screen reader when it is selected on the sheet or in Steps: what it says and what it gives. */
export const describe = (r: Region) => {
  const o = outs().get(r.id), n = S().regions.filter(x => !isHead(x) && (x.kind !== "text" || x.text.trim())).findIndex(x => x.id === r.id) + 1;
  const what = r.kind === "text" ? (r.text.split("\n")[0] || "empty text") : r.kind === "math" || r.kind === "check" || r.kind === "solve" ? pretty(r.text) : `${KIND_NAME[r.kind] ?? r.kind}${r.text ? `: ${pretty(r.text)}` : ""}`;
  const res = o?.error ? `error: ${o.error.msg}` : o?.check ? `${o.check.pass ? "pass" : "fail"}${o.check.ratio != null ? `, utilisation ${ratio(o.check.ratio)}` : ""}` : o?.value ? `equals ${o.value}${o.unit ? ` ${o.unit}` : ""}` : "";
  return `${isHead(r) ? "Heading" : `Line ${n}`}: ${what}${res ? `, ${res}` : ""}`;
};
const KIND_NAME: Record<string, string> = { plot: "plot", table: "table", image: "picture", material: "material", program: "program", solve: "solve" };
const isHead = (r: Region) => r.kind === "text" && (r.style === "heading" || r.style === "subheading");
const has = (q: string, ...t: string[]) => !q || t.join(" ").toLowerCase().includes(q.toLowerCase());
/** Keeps the pointer from taking the cursor out of the line being edited. */
const keepFocus = (e: MouseEvent) => e.preventDefault();

const Frame = (p: { title: string; help: string; count?: string; find?: [() => string, (v: string) => void, string]; children: JSX.Element }) => (
  <>
    <header><h2 class="ptitle">{p.title}</h2>{p.count && <span class="pcount">{p.count}</span>}<Help k={p.help} /><span class="grow" /><button class="x" title="Close (Ctrl+B)" aria-label="Close the pane" onClick={() => togglePane(pane()!)}>×</button></header>
    <Show when={p.find}>{f => <input class="pfind" type="search" placeholder={f()[2]} aria-label={f()[2]} value={f()[0]()} onInput={e => f()[1](e.currentTarget.value)} />}</Show>
    <div class="pbody">{p.children}</div>
  </>
);

/** Steps: the calculation in order, under its headings; inputs highlighted, results, checks and errors at the right. */
const Steps = () => {
  const [q, setQ] = createSignal(""), [shut, setShut] = createSignal<number[]>([]);
  let list!: HTMLDivElement;
  const rows = createMemo(() => {
    const rs = out()?.sheet.regions ?? [];
    let n = 0, head = 0, sub = 0;
    return rs.map(r => {
      if (r.kind === "text" && r.style === "heading") { head = r.id; sub = 0; return { r, n: 0, head: 0, sub: 0 }; }
      if (r.kind === "text" && r.style === "subheading") { sub = r.id; return { r, n: 0, head, sub: 0 }; }
      return { r, n: r.kind === "text" && !r.text.trim() ? 0 : ++n, head, sub };
    });
  });
  const label = (r: Region) => r.kind === "table" ? `Table${r.text ? `: ${r.text}` : ""}` : r.kind === "image" ? `Picture${r.text ? `: ${r.text}` : ""}` : r.kind === "material" ? `Material${r.text ? `: ${r.text}` : ""}` : r.kind === "program" ? `Program: ${pretty(r.text)}` : pretty(r.text) || "(empty)";
  const right = (r: Region): JSX.Element => {
    const o = outs().get(r.id);
    if (o?.error) return <span class="perr" title={o.error.msg}>⚠ error</span>;
    if (o?.check) return <span class="pchk"><Badge pass={o.check.pass} /> {ratio(o.check.ratio)}</span>;
    if (o?.value && r.kind === "math") return <span class="pval">{o.value} {o.unit}</span>;
    if (o?.table) return <span class="pval">{o.table.rows} rows</span>;
    return KIND_NAME[r.kind] ? <span class="pval">{KIND_NAME[r.kind]}</span> : "";
  };
  const shown = () => rows().filter(x => (q() ? has(q(), x.r.text) && !isHead(x.r) : !shut().includes(x.head) && !shut().includes(x.sub)) && (x.r.kind !== "text" || isHead(x.r) || q() || x.r.text.trim()));
  const fold = (id: number) => setShut(shut().includes(id) ? shut().filter(i => i !== id) : [...shut(), id]);
  const move = (d: number) => {
    const s = shown(), i = s.findIndex(x => x.r.id === selId());
    const t = s[i < 0 ? (d > 0 ? 0 : s.length - 1) : i + d]; // headings too: Enter or the arrows fold them
    if (t) setSelId(t.r.id);
  };
  createEffect(on(selId, id => queueMicrotask(() => list?.querySelector<HTMLElement>(`[data-step="${id}"]`)?.scrollIntoView({ block: "nearest" }))));
  return (
    <Frame title="Steps" help="steps" count={String(rows().filter(x => x.n).length)} find={[q, setQ, "Find a step or a name"]}>
      <div class="steps" ref={list} role="tree" aria-label="Steps of the calculation" tabindex="0" aria-activedescendant={shown().some(x => x.r.id === selId()) ? `step-${selId()}` : undefined}
        onKeyDown={e => {
          const head = isHead(S().regions.find(r => r.id === selId()) ?? ({} as Region));
          if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); move(e.key === "ArrowDown" ? 1 : -1); }
          else if (head && (e.key === "Enter" || (e.key === "ArrowRight") === shut().includes(selId()) && (e.key === "ArrowRight" || e.key === "ArrowLeft"))) { e.preventDefault(); fold(selId()); }
          else if (e.key === "Enter" && selId()) { e.preventDefault(); setEditId(selId()); }
        }}>
        <Show when={rows().length} fallback={<p class="muted pempty">The calculation's lines appear here in order as you write them: click one to go to it.</p>}>
          <For each={shown()}>{x => isHead(x.r)
            ? <div class="phead" role="treeitem" id={`step-${x.r.id}`} aria-level={x.r.style === "subheading" ? 2 : 1} aria-selected={selId() === x.r.id} classList={{ sub: x.r.style === "subheading", on: selId() === x.r.id }} data-step={x.r.id} aria-expanded={!shut().includes(x.r.id)}
              onClick={() => { fold(x.r.id); setSelId(x.r.id); }}><span aria-hidden="true">{shut().includes(x.r.id) ? "▸" : "▾"}</span> {x.r.text || "Heading"}</div>
            : <div class="pstep" role="treeitem" id={`step-${x.r.id}`} aria-level={x.sub ? 3 : x.head ? 2 : 1} aria-selected={selId() === x.r.id} classList={{ on: selId() === x.r.id, inp: x.r.style === "input", txt: x.r.kind === "text", hid: !!x.r.hide }} data-step={x.r.id}
              title={x.r.text} onClick={() => setSelId(x.r.id)} onDblClick={() => { setSelId(x.r.id); setEditId(x.r.id); }}>
              <i>{x.n}</i><span>{label(x.r)}</span>{right(x.r)}</div>}</For>
        </Show>
      </div>
    </Frame>
  );
};

/** Variables: every name with its value; the one picked shows where it is defined and used. */
const Vars = () => {
  const [q, setQ] = createSignal(""), [pick, setPick] = createSignal("");
  const vars = () => (out()?.calc.vars ?? []).filter(v => has(q(), v.name, v.value, v.unit));
  const num = (id: number) => { let n = 0; for (const r of S().regions) { if (!isHead(r) && (r.kind !== "text" || r.text.trim())) n++; if (r.id === id) return n; } return 0; };
  const uses = (name: string, def: number) => { const re = new RegExp(`(^|[^A-Za-z0-9_])${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?![A-Za-z0-9_])`); return S().regions.filter(r => r.id !== def && r.kind !== "text" && re.test(r.text)); };
  const v = () => out()?.calc.vars.find(x => x.name === pick());
  return (
    <Frame title="Variables" help="vars" count={String(out()?.calc.vars.length ?? 0)} find={[q, setQ, "Find a name or a value"]}>
      <Show when={vars().length} fallback={<p class="muted pempty">Every name the sheet defines appears here with its value and unit.</p>}>
        <table class="vlist"><tbody><For each={vars()}>{x => <tr classList={{ on: pick() === x.name }} onClick={() => { setPick(x.name); setSelId(x.id); }} title="Go to the line that defines it"><td><Tex s={x.tex} /></td><td class="r">{x.value}</td><td>{x.unit}</td><td class="ln">{num(x.id)}</td></tr>}</For></tbody></table>
      </Show>
      <Show when={v()}>{x => <div class="vwhere"><h3>{x().name}</h3>
        <p>Defined in step <button class="lnk" onClick={() => setSelId(x().id)}>{num(x().id)}</button>{uses(x().name, x().id).length ? <>, used in step{uses(x().name, x().id).length > 1 ? "s" : ""} <For each={uses(x().name, x().id)}>{(r, i) => <>{i() ? ", " : ""}<button class="lnk" onClick={() => setSelId(r.id)}>{num(r.id)}</button></>}</For></> : ", not used below"}.</p></div>}</Show>
    </Frame>
  );
};

/** Checks: failures first, then the passes, then the lines with errors. */
const Checks = () => {
  const cs = () => (out()?.calc.regions ?? []).filter(r => r.check).sort((a, b) => +a.check!.pass - +b.check!.pass);
  const errs = () => (out()?.calc.regions ?? []).filter(r => r.error);
  const c = () => out()?.calc;
  return (
    <Frame title="Checks" help="checks" count={c()?.summary?.checks ? `${c()!.summary.pass} of ${c()!.summary.checks} pass` : ""}>
      <Show when={cs().length} fallback={<p class="muted pempty">No checks yet. A check compares a result with a limit: check P ≤ P_motor gives PASS or FAIL and the utilisation.</p>}>
        <table class="vchecks"><tbody><For each={cs()}>{r => <tr onClick={() => setSelId(r.id)} title="Go to the check"><td><Tex s={r.latex} /></td><td class="r">{ratio(r.check!.ratio)}</td><td><Badge pass={r.check!.pass} /></td></tr>}</For></tbody></table>
      </Show>
      <Show when={errs().length}><h3 class="perrh">⚠ {errs().length} line{errs().length > 1 ? "s" : ""} with errors</h3>
        <For each={errs()}>{r => <button class="perrl" onClick={() => setSelId(r.id)}>{r.error!.msg}</button>}</For></Show>
    </Frame>
  );
};

/** A key: what it shows, what it types (| marks where the cursor goes) and what it is. */
type Key = [string, string, string?];
const put = (t: string, line = false) => { const i = t.indexOf("|"); return i < 0 ? typeText(t, 0, line) : typeText(t.replace("|", ""), t.length - 1 - i, line); };
const SYMBOLS: [string, Key[]][] = [
  ["Operators", [["+", " + "], ["−", " - "], ["×", "*"], ["÷", "/"], ["xⁿ", "^", "power"], ["√", "sqrt(|)", "square root"], ["( )", "(|)", "brackets"], ["=", " = "], ["≤", " <= "], ["≥", " >= "], ["<", " < "], [">", " > "], ["x₁", "_", "subscript: an underscore, then the subscript"], ["..", " .. ", "a range: x = 0, 0.1 .. 10"], ["[ ]", "[|]", "a vector: [1, 2, 3]"], ["#", "  # ", "a note after the line"]]],
  ["Greek", Object.entries(GREEK).map(([n, g]) => [g, n, n] as Key)],
  ["Complex", [["j", "j", "the imaginary unit: 4j, R + j*omega*L"], ["∠", "∠", "magnitude and angle: 230 V∠-30°"], ["|z|", "abs(|)", "magnitude"], ["arg", "arg(|)", "angle"], ["z̄", "conj(|)", "conjugate"], ["∥", "par(|, )", "in parallel: par(Z1, Z2)"], ["dB", "db(|)", "decibels: 20·log₁₀|x|"]]],
  ["Calculus and algebra", [["∫", "integral(|, x, , )", "integral(f, x, a, b): the integral of f in x from a to b"], ["d/dx", "derivative(|, x, )", "derivative(f, x, x0): the derivative at x0"], ["roots", "polyroots([|])", "roots of v0 + v1·x + v2·x² + …"], ["simplify", "simplify(|)", "in lowest terms"], ["expand", "expand(|)", "multiplied out"], ["factor", "factor(|)", "as a product"]]],
];
const Symbols = () => {
  const [q, setQ] = createSignal("");
  const groups = () => [...SYMBOLS, ["Constants", (lists()?.constants ?? []).map(c => [c[0], c[0], c[1]] as Key)] as [string, Key[]]]
    .map(([g, ks]) => [g, ks.filter(k => has(q(), k[0], k[1], k[2] ?? "", g))] as [string, Key[]]).filter(g => g[1].length);
  return (
    <Frame title="Symbols" help="symbols" find={[q, setQ, "Find: sqrt, alpha, ≤ …"]}>
      <p class="muted phint">A click types it where the cursor is in the selected line.</p>
      <For each={groups()}>{([g, ks]) => <section class="psec"><h3>{g}</h3><div class="psym">
        <For each={ks}>{k => <button classList={{ wide: k[0].length > 3 }} title={k[2] ? `${k[2]} (${k[1].replace("|", "").trim()})` : k[1].trim()} onMouseDown={keepFocus} onClick={() => put(k[1])}>{k[0]}</button>}</For></div></section>}</For>
    </Frame>
  );
};

/** A function's signature as text to type: pipe_dp(Q, D, L, ε, ρ, μ) → pipe_dp(, , , , , ), the cursor in the first place. */
export const template = (sig: string): [string, number] => {
  const m = sig.match(/^([^(]+)\((.*)\)$/);
  if (!m) return [sig, 0];
  const args = m[2].split(",").map(a => a.trim()).filter(a => a !== "…");
  const t = `${m[1]}(${args.map(a => a === "air" ? a : "").join(", ")})`;
  const first = args[0] === "air" ? m[1].length + 1 + "air, ".length : m[1].length + 1;
  return [t, t.length - first];
};
/** Statements that are whole lines, before the functions. */
const STATEMENTS: [string, string, string][] = [
  ["check a ≤ b", "check | <= ", "PASS or FAIL against a limit, with the utilisation"],
  ["solve f = 0 for x in a .. b", "solve | = 0 for x in 0 .. 10", "the value that makes an equation true, in a range or from guesses"],
  ["minimize f for x in a .. b", "minimize | for x in 0 .. 10", "the least value, over a range or from guesses with constraints; maximize the greatest"],
  ["ode x' = f for t in a .. b from x = x0", "ode x' = | for t in 0 s .. 10 s from x = ", "a differential equation in time; x(t) can then be used and plotted"],
  ["fit f(x) = model to xs, ys", "fit f(x) = a*x + b to |, ", "a model fitted to data by least squares, with units"],
  ["plot f for x in a .. b", "plot | for x in 0 .. 10", "a plot of one or more expressions"],
  ["contour z for x in a .. b, y in c .. d", "contour | for x in 0 .. 1, y in 0 .. 1", "a contour plot: a value over two inputs, coloured, with lines at round levels"],
  ["study results for x in a .. b", "study | for x in 0 .. 10", "a parameter study: the lines above worked out again for each value of an input, the results in a table"],
  ["G(s) = transfer function", "G(s) = |1/(s + 1)", "a transfer function of s, for poles, step responses and margins (Dynamics)"],
];
const Functions = () => {
  const [q, setQ] = createSignal(""), [open, setOpen] = createSignal<string[]>(["Statements"]);
  const groups = () => [["Statements", STATEMENTS.map(s => [s[0], s[2]] as [string, string])] as [string, [string, string][]], ...(lists()?.groups ?? [])]
    .map(([g, fs]) => [g, fs.filter(f => has(q(), f[0], f[1], g))] as [string, [string, string][]]).filter(g => g[1].length);
  const insert = (g: string, sig: string) => g === "Statements" ? put(STATEMENTS.find(x => x[0] === sig)![1], true) : typeText(...template(sig));
  return (
    <Frame title="Functions" help="functions" find={[q, setQ, "Find: pressure drop, steam, rms …"]}>
      <For each={groups()}>{([g, fs]) => { const shownOpen = () => !!q() || open().includes(g); return <section class="psec fn">
        <button class="pgrp" aria-expanded={shownOpen()} onClick={() => setOpen(open().includes(g) ? open().filter(x => x !== g) : [...open(), g])}>{shownOpen() ? "▾" : "▸"} {g} <small>{fs.length}</small></button>
        <Show when={shownOpen()}><For each={fs}>{f => <button class="pfn" title={`${f[0]}: ${f[1]}`} onMouseDown={keepFocus} onClick={() => insert(g, f[0])}><code>{f[0]}</code><small>{f[1]}</small></button>}</For></Show>
      </section>; }}</For>
    </Frame>
  );
};

const COMMON = ["m", "mm", "kg", "s", "h", "N", "kN", "Pa", "kPa", "MPa", "bar", "W", "kW", "J", "kJ", "°C", "K", "m^3/h", "L/s", "rpm"];
const Units = () => {
  const [q, setQ] = createSignal(""), [open, setOpen] = createSignal<string[]>([]);
  const groups = () => { const m = new Map<string, Lists["units"]>(); for (const u of lists()?.units ?? []) if (has(q(), ...u)) m.set(u[2], [...(m.get(u[2]) ?? []), u]); return [...m.entries()]; };
  return (
    <Frame title="Units" help="units" find={[q, setQ, "Find: pressure, psi, flow …"]}>
      <Show when={!q()}><section class="psec"><h3>Common</h3><div class="psym"><For each={COMMON}>{u => <button classList={{ wide: u.length > 3 }} onMouseDown={keepFocus} onClick={() => typeText(` ${u}`)}>{u}</button>}</For></div></section></Show>
      <For each={groups()}>{([g, us]) => { const shownOpen = () => !!q() || open().includes(g); return <section class="psec fn">
        <button class="pgrp" aria-expanded={shownOpen()} onClick={() => setOpen(open().includes(g) ? open().filter(x => x !== g) : [...open(), g])}>{shownOpen() ? "▾" : "▸"} {g} <small>{us.length}</small></button>
        <Show when={shownOpen()}><For each={us}>{u => <button class="pfn unit" title={u[3]} onMouseDown={keepFocus} onClick={() => typeText(` ${u[0]}`)}><code>{u[0]}</code><small>{u[1]}</small></button>}</For></Show>
      </section>; }}</For>
    </Frame>
  );
};

const PANES: Record<Pane, () => JSX.Element> = { steps: Steps, vars: Vars, checks: Checks, symbols: Symbols, functions: Functions, units: Units };
/** The open pane, with a grip at its right edge to make it wider or narrower (kept for next time). */
export const SidePane = () => {
  const grip = (e: PointerEvent) => {
    e.preventDefault();
    const x0 = e.clientX, w0 = paneW(), el = e.currentTarget as HTMLElement, aside = el.parentElement!; el.setPointerCapture(e.pointerId);
    let w = w0;
    const mv = (ev: PointerEvent) => { w = Math.max(220, Math.min(560, w0 + ev.clientX - x0)); aside.style.width = `${w}px`; };
    const up = () => { for (const n of ["pointermove", "pointerup", "pointercancel", "lostpointercapture"]) el.removeEventListener(n, n === "pointermove" ? mv as EventListener : up); setPaneW(w); };
    el.addEventListener("pointermove", mv); for (const n of ["pointerup", "pointercancel", "lostpointercapture"]) el.addEventListener(n, up);
  };
  // Keyed, so another pane (or closing and opening again) also clears a pane that could not be shown.
  return <Show when={pane()} keyed>{k => <aside class="lpane" data-pane={k} style={{ width: `min(${paneW()}px, 85%)` }} aria-label={`${k} pane`}
    onKeyDown={e => { if (e.key === "Escape" && narrow()) { e.preventDefault(); togglePane(k); } }}>
    <ErrorBoundary fallback={<p class="muted pempty">The pane could not be shown. <button class="lnk" onClick={() => togglePane(k)}>Close it</button></p>}>{PANES[k]()}</ErrorBoundary>
    <div class="pgrip" title="Drag to make the pane wider or narrower" onPointerDown={grip} /></aside>}</Show>;
};
