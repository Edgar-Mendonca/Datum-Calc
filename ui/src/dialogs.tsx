// Dialogs: title block, getting started, glossary, shortcuts, save before closing.
import { For, Show, createSignal, createResource } from "solid-js";
import { Lists, TitleBlock } from "./api";
import { typeText, C } from "./cmds";
import { act, call, closeDialog, openDialog, S, opts, setOpts, toast } from "./store";
import { Dialog } from "./ui";

const FIELDS: [keyof TitleBlock, string][] = [["project", "Project"], ["number", "Calc number"], ["title", "Title"], ["by", "Prepared by"], ["checked", "Checked by"], ["date", "Date"], ["rev", "Revision"], ["company", "Company"], ["client", "Client"]];
export const titleBlock = () => openDialog(() => {
  const [t, setT] = createSignal<TitleBlock>({ ...S().title });
  const ok = () => act({ Batch: FIELDS.filter(([k]) => t()[k] !== S().title[k]).map(([k]) => ({ Title: { field: k, value: t()[k] } })).concat(t().logo !== S().title.logo ? [{ Title: { field: "logo", value: t().logo } }] : []) });
  return (
    <Dialog title="Title block" help="titleblock" ok={ok}>
      <div class="form">
        <For each={FIELDS}>{([k, l]) => <><label>{l}</label><input value={t()[k]} onInput={e => setT({ ...t(), [k]: e.currentTarget.value })} /></>}</For>
        <label>Logo</label><div class="inline">{t().logo && <img src={t().logo} class="logoprev" />}
          <button class="btn sm" onClick={async () => { const l = await call<string | null>("pick_image"); if (l) setT({ ...t(), logo: l }); }}>Choose picture…</button>
          <Show when={t().logo}><button class="btn sm" onClick={() => setT({ ...t(), logo: "" })}>Remove</button></Show>
          <Show when={!t().logo && opts().logo}><button class="btn sm" onClick={() => setT({ ...t(), logo: opts().logo })}>Use my company logo</button></Show></div>
        <label></label><div class="inline"><button class="btn sm" title="New sheets, packs and templates start with this company, client, people and logo" onClick={async () => {
          const o = { ...opts(), company: t().company, client: t().client, by: t().by, checked: t().checked, logo: t().logo };
          if (await call("set_options", { opts: o })) { setOpts(o); toast("New sheets will start with this title block.", true); }
        }}>Use for new sheets</button><span class="muted">company, client, people and logo</span></div>
      </div>
    </Dialog>
  );
});

/** File › Save as template: the sheet under a name, to start new sheets from. */
export const saveTemplate = (then?: () => void) => openDialog(() => {
  const [name, setName] = createSignal(S().title.title || S().name || "");
  const save = async () => { if (await call("save_template", { name: name() }) === undefined) return false; toast(`Saved the template “${name().trim()}”.`, true); then?.(); return true; };
  // A template of the same name is replaced only when asked; a failed save keeps the dialog open.
  const ok = async () => {
    const list = await call<{ name: string }[]>("templates") ?? [];
    if (!list.some(t => t.name.toLowerCase() === name().trim().toLowerCase())) return save();
    // The question opens over this dialog (which stays, false); once replaced, both close.
    confirm(`Replace the template “${name().trim()}”?`, "Replace", async () => { if (await save()) closeDialog(); });
    return false;
  };
  return (
    <Dialog title="Save as template" help="templates" ok={ok}>
      <div class="form"><label>Name</label><input value={name()} placeholder="Pump sizing, company standard" onInput={e => setName(e.currentTarget.value)} /></div>
      <p class="muted">New sheets made from it start with its regions and title block, dated today.</p>
    </Dialog>
  );
});

/** A yes-or-no question before something that cannot be undone. */
/** Which sheet of a workbook to read (0.2.34): the sheets that have values, in order. */
export const pickSheet = (sheets: string[], then: (sheet: string) => unknown) => openDialog(() => (
  <Dialog title="Which sheet?">
    <p>This workbook has values on {sheets.length} sheets. Choose the one to read as a table.</p>
    <div class="sheetpick"><For each={sheets}>{s => <button class="btn" onClick={() => { closeDialog(); then(s); }}>{s}</button>}</For></div>
  </Dialog>
));

/** The file changed on disk since this sheet was opened (0.2.34): replace it, or save this sheet under another name. */
export const saveConflict = (msg: string, then?: () => unknown) => openDialog(() => (
  <Dialog title="The file changed on disk" okText="Save Anyway" ok={async () => { if (await C.save(false, true)) await then?.(); return true; }}
    extra={<button class="btn" onClick={() => { closeDialog(); C.save(true); }}>Save As…</button>}>
    <p>{msg}</p><p class="muted">Save Anyway replaces the file on disk with this sheet. Save As keeps both.</p>
  </Dialog>
));

/** A file that did not read exactly (0.2.34): it opened as an unsaved copy, with what was lost or changed. */
export const damaged = (notes: string[]) => openDialog(() => (
  <Dialog title="The file was damaged" help="files">
    <p>Part of this file could not be read as it was saved. It opened as an <b>unsaved copy</b>: the original file is not changed. Check the sheet, then save it under a new name.</p>
    <ul class="dmg"><For each={notes}>{n => <li>{n}</li>}</For></ul>
  </Dialog>
));

export const confirm = (text: string, okText: string, then: () => unknown) => openDialog(() => (
  <Dialog title="Are you sure?" okText={okText} ok={async () => { await then(); return true; }}><p>{text}</p></Dialog>
));

export const gettingStarted = () => openDialog(() => (
  <Dialog title="Getting started" wide>
    <div class="gloss">
      <h3>A calc sheet in three steps</h3>
      <dl><dt>1. Write the equations</dt><dd>Insert a math region (Ctrl+M) and type an equation with its units, such as <code>Q = 120 m^3/h</code>. Each line can use the names defined above it: <code>P = rho*g*Q*H/eta</code>.</dd>
        <dt>2. Check the results</dt><dd>Insert a check such as <code>check sigma &lt;= sigma_allow</code>. It shows PASS or FAIL and how much of the limit is used.</dd>
        <dt>3. Print the calc sheet</dt><dd>Fill in the title block (Home › Title Block) and press Ctrl+P. Choose Save as PDF to make a PDF to hand in.</dd></dl>
      <h3>Start from a calc pack</h3>
      <dl><dt>File › New from pack</dt><dd>Ten ready sheets for pumps, pipes, compressors, heat exchangers, pressure vessels, beams, bolts and motors. Change the highlighted inputs at the top; the results and checks follow.</dd></dl>
      <h3>Typing maths</h3>
      <dl><dt>Names</dt><dd>Greek letters by name (<code>sigma</code>, <code>rho</code>, <code>eta</code>); a subscript after an underscore (<code>sigma_allow</code>).</dd>
        <dt>Operators</dt><dd><code>+ - * / ^</code> and brackets; <code>sqrt(x)</code>, <code>sin(30 deg)</code>, <code>ln</code>, <code>exp</code>, <code>min</code>, <code>max</code>, <code>abs</code>, <code>if(a &gt; b, x, y)</code>.</dd>
        <dt>Notes</dt><dd>Text after # describes the line: <code>Q = 120 m^3/h  # rated flow</code>.</dd>
        <dt>Units</dt><dd>Put the unit after the number: <code>2.5 kN*m</code>, <code>9.81 m/s^2</code>, <code>20 °C</code>. Results keep their units; mixing metres and seconds is an error shown on that line.</dd></dl>
      <h3>Finding things</h3>
      <dl><dt>Tell me (Ctrl+K)</dt><dd>Type what you want to do, such as “print”, “check”, “units”.</dd><dt>The ? beside each tool</dt><dd>Says what the tool is for and how to use it.</dd></dl>
    </div>
  </Dialog>
));

const GLOSSARY: [string, [string, string][]][] = [
  ["Calc sheets", [["Region", "One block of the sheet: an equation, text, a check, a solve, a plot, a table or a picture. Regions are worked out from top to bottom."],
    ["Title block", "The box at the top of each printed page with the project, calc number, title, who prepared and checked it, the date and the revision."],
    ["Revision", "A letter or number that changes each time the calculation is issued again (A, B, C or 0, 1, 2)."],
    ["Reference", "The textbook, standard or paper an equation comes from, printed at the end of the sheet."]]],
  ["Units", [["Dimension", "What kind of quantity a value is: length, mass, time, temperature, current, amount of substance, luminous intensity, or a combination such as force (mass × length / time²)."],
    ["Absolute and difference temperature", "20 °C is a temperature (293.15 K); a rise of 20 °C is a difference of 20 K. Datum Calc keeps them apart so conversions are right."],
    ["Torque and energy", "Both are a force times a length. A force times a length, or a power over a speed, shows in N·m (lbf·ft); a power times a time shows in J (BTU). Either can be chosen in the unit menu."],
    ["Complex number", "A value with a real and an imaginary part, used for AC circuits: (3 + 4j) Ω, or 5 Ω∠53.13°. Shown as 3 + 4j, or as magnitude and angle with View › Polar."],
    ["Property functions", "water_…(two of T, p, h, s, x) for water and steam by IAPWS-IF97, and gas_…(gas, T) for air and common gases as ideal gases, with units."],
    ["unit", "A unit of the sheet's own, for the lines below: unit bbl_oil = 158.987 L."],
    ["minimize", "The least value of an expression (maximize: the greatest) over a range, or from starting guesses with constraints after with; the line defines the variables at the optimum and names the limits that govern (0.2.19)."],
    ["ode", "Differential equations in time (or any variable), solved with units from starting values; each state becomes a function of time, such as x(2 s)."],
    ["Humidity ratio", "The mass of water vapour per mass of dry air in moist air, W; it stays the same when air is heated, cooled without condensing, or mixed by dry-air mass. psy_w(T, RH) (0.2.17)."],
    ["Modified Goodman line", "The fatigue criterion σa/Se + σm/Sut = 1/n between the endurance limit and the ultimate strength; goodman(σa, σm, Se, Sut) gives n (0.2.16)."],
    ["Symmetrical components", "Any three phasors split into a zero-sequence, a positive-sequence and a negative-sequence set; unbalanced faults and loads are worked out with them. symcomp(Va, Vb, Vc) (0.2.15)."],
    ["ε-NTU", "A heat exchanger's effectiveness ε, the duty over the most it could transfer, as a function of NTU = UA/C_min and Cr = C_min/C_max; eff_counter, eff_shell and the others (0.2.14)."],
    ["Friction factor", "The Darcy friction factor f in Δp = f·(L/D)·ρv²/2: 64/Re for laminar flow, from the Colebrook–White equation for turbulent flow; fdarcy(Re, ε/D) (0.2.13)."],
    ["Sampled signal", "A vector of values taken at equal times, such as a current recorded at 5 kHz; spectrum, rms, thd, lowpass and trapz work on it with its units (0.2.12)."],
    ["Transfer function", "A function of s, G(s) = K/(tau*s + 1): the Laplace transform of a system's output over its input. poles, zeros, step, overshoot, settling, pm and gm work on it by name (0.2.11)."],
    ["Fit", "fit f(x) = model to xs, ys: the model's parameters found by least squares from data, with units and R²; f is defined for the lines below."],
    ["Program region", "A region of several lines with if, else, for, while and break; the names it sets are defined below, or, with a first line such as f(x) =, it is a function that returns a value."],
    ["Material region", "A region that picks a material from the library and defines its properties as names with units (ρ_steel, E_steel, σ_y,steel), with their ranges and sources."],
    ["Exact maths", "Fractions kept as fractions and algebra on symbols: simplify, expand and factor give expressions such as (x + 1)(x − 1); View › Fractions shows results that are fractions as 1/3."],
    ["Hz, rad/s and rpm", "A frequency in Hz counts cycles a second; an angular frequency in rad/s counts radians (ω = 2πf, so 50 Hz is 314.2 rad/s); rpm counts revolutions a minute (50 Hz is 3000 rpm)."],
    ["Bode plot", "Gain in decibels (db) and phase (arg) of a transfer function against frequency on a log axis: plot … for f in 10 Hz .. 100 kHz log."],
    ["SI and US", "The two unit systems results can be shown in: SI (m, kg, s, N, Pa, W) or US customary (ft, lb, psi, hp, °F)."]]],
  ["Checks", [["Utilisation", "The value checked divided by its limit. 0.82 means 82 % of the limit is used; above 1.00 the check fails."],
    ["PASS / FAIL", "Whether the comparison in a check region holds."]]],
];
export const glossary = () => openDialog(() => {
  const [q, setQ] = createSignal("");
  return (
    <Dialog title="Glossary" wide>
      <input class="find" placeholder="Search terms" value={q()} onInput={e => setQ(e.currentTarget.value)} />
      <div class="gloss"><For each={GLOSSARY}>{([h, list]) => { const f = () => list.filter(x => (x[0] + x[1]).toLowerCase().includes(q().toLowerCase())); return <Show when={f().length}><h3>{h}</h3><dl><For each={f()}>{([t, d]) => <><dt>{t}</dt><dd>{d}</dd></>}</For></dl></Show>; }}</For></div>
    </Dialog>
  );
});

export const shortcuts = () => openDialog(() => (
  <Dialog title="Keyboard shortcuts">
    <table class="keys"><tbody><For each={[["Ctrl+M", "New math region"], ["Ctrl+T", "New text region"], ["Enter or F2", "Edit the selected region"], ["Esc", "Finish editing"], ["↑ / ↓", "Select the region above or below"],
      ["Alt+↑ / Alt+↓", "Move the region up or down"], ["Delete", "Delete the region"], ["Ctrl+D", "Duplicate the region"], ["Ctrl+Shift+M", "New math region above"], ["Ctrl+C / Ctrl+V", "Copy and paste regions"], ["Ctrl+Z / Ctrl+Y", "Undo, redo"],
      ["Ctrl+S", "Save"], ["Ctrl+O", "Open"], ["Ctrl+N", "New sheet"], ["Ctrl+P", "Print or save as PDF"], ["Ctrl+K or Alt+Q", "Tell me what you want to do"], ["Ctrl+F1", "Collapse or pin the ribbon"], ["Ctrl+B", "Show or hide the pane at the left"], ["F6 / Shift+F6", "Go to the next or previous area: title bar, tabs, ribbon, left bar, pane, sheet, status bar"], ["↑ / ↓ in a menu", "Move between its items; → opens a submenu, Esc closes"], ["F1", "This list"]]}>{([k, v]) => <tr><td>{k}</td><td>{v}</td></tr>}</For></tbody></table>
  </Dialog>
));

/** Confirms closing with unsaved changes. */
export const confirmClose = (then: (discarded?: boolean) => void) => openDialog(() => (
  <Dialog title="Save changes?" okText="Save" cancel="Cancel" ok={async () => { const ok = await C.save(false, false, then); if (ok) then(); return true; }}
    extra={<button class="btn" onClick={() => { closeDialog(); then(true); }}>Don't save</button>}>
    <p>Do you want to save the changes to “{S().name}”?</p>
  </Dialog>
));

/** Preferred units (0.2.32): for each kind of quantity, the unit results are shown in when they have none of their
 *  own. The engine checks them and shows the results; this only lists the units of each kind to choose from. */
export const preferredUnits = () => openDialog(() => {
  const [lists] = createResource(() => call<Lists>("lists"));
  const [pick, setPick] = createSignal<Record<string, string>>({});
  // Kinds with a choice of units (a plain number has none), and the sheet's current choice for each.
  // A kind that holds several quantities (Electric: current, voltage …) is one row per quantity, named by its units;
  // the base SI unit is a choice too where it has no symbol of its own (m/s², m³/s).
  const kinds = () => {
    const m = new Map<string, { group: string; base: string; us: string[] }>();
    // One spelling per unit (no aliases), and temperature scales, not differences (°C shows a difference as Δ°C).
    const skip = new Set([...(lists()?.aliases ?? []), "Δ°C", "Δ°F"]);
    for (const [sym, , group, base] of lists()?.units ?? []) if (base && !skip.has(sym)) { const k = `${group}|${base}`; const e = m.get(k) ?? { group, base, us: [] }; e.us.push(sym); m.set(k, e); }
    const many = (g: string) => [...m.values()].filter(e => e.group === g).length > 1;
    return [...m.values()].map(e => {
      const us = !/[·(]/.test(e.base) && !e.base.startsWith("1/") && !e.us.includes(e.base) ? [e.base, ...e.us] : e.us;
      return [many(e.group) ? `${e.group} (${us.slice(0, 3).join(", ")})` : e.group, us] as [string, string[]];
    }).filter(([, us]) => us.length > 1);
  };
  const now = (g: string, us: string[]) => pick()[g] ?? (S().prefer ?? []).find(p => us.includes(p)) ?? "";
  const chosen = () => kinds().map(([g, us]) => now(g, us)).filter(Boolean);
  const shown = (u: string) => u === "gn" ? "g (standard gravity)" : u;
  return (
    <Dialog title="Preferred units" wide help="results" ok={() => act({ SheetSet: { field: "prefer", value: chosen() } })}
      extra={<button class="btn" title="New sheets start with these preferred units" onClick={async () => { const o = { ...opts(), prefer: chosen() }; if (await call("set_options", { opts: o })) { setOpts(o); toast("New sheets will start with these preferred units.", true); } }}>Use for New Sheets</button>}>
      <p class="muted">The unit each kind of quantity is shown in when a result has none of its own. A result's own unit (its ▾ menu) still wins, and a number typed with a unit keeps it. Only how results are shown changes, never what is worked out.</p>
      <div class="form prefer">
        <For each={kinds()}>{([g, us]) => <><label>{g}</label>
          <select value={now(g, us)} onChange={e => setPick({ ...pick(), [g]: e.currentTarget.value })}>
            <option value="">Automatic</option><For each={us}>{u => <option value={u}>{shown(u)}</option>}</For>
          </select></>}</For>
      </div>
    </Dialog>
  );
});

/** Every unit (by kind), constant and function; a click types it into the region being edited. */
export const unitsList = (start = "units") => openDialog(() => {
  const [lists] = createResource(() => call<Lists>("lists"));
  const [tab, setTab] = createSignal(start), [q, setQ] = createSignal("");
  const match = (...t: string[]) => t.join(" ").toLowerCase().includes(q().toLowerCase());
  const groups = () => { const m = new Map<string, Lists["units"]>(); for (const u of lists()?.units ?? []) if (match(...u)) m.set(u[2], [...(m.get(u[2]) ?? []), u]); return [...m.entries()]; };
  const ins = (t: string) => { closeDialog(); setTimeout(() => typeText(t)); };
  return (
    <Dialog title="Units, constants and functions" wide>
      <div class="ulhead"><div class="seg"><For each={[["units", "Units"], ["constants", "Constants"], ["functions", "Functions"]]}>{([k, l]) => <button classList={{ on: tab() === k }} onClick={() => setTab(k)}>{l}</button>}</For></div>
        <input class="find" placeholder="Search, such as pressure or psi" value={q()} onInput={e => setQ(e.currentTarget.value)} /></div>
      <p class="muted">Click one to type it into the region you are editing. Units go after a number: <code>120 m^3/h</code>, <code>2.5 kN*m</code>; combine them with * / ^ and brackets.</p>
      <div class="ulist">
        <Show when={tab() === "units"}><For each={groups()}>{([g, us]) => <section><h3>{g}</h3><table><tbody><For each={us}>{u => <tr onClick={() => ins(` ${u[0]}`)}><td class="sym">{u[0]}</td><td>{u[1]}</td><td class="muted">{u[3]}</td></tr>}</For></tbody></table></section>}</For></Show>
        <Show when={tab() === "constants"}><table><tbody><For each={(lists()?.constants ?? []).filter(c => match(...c))}>{c => <tr onClick={() => ins(c[0])}><td class="sym">{c[0]}</td><td>{c[1]}</td></tr>}</For></tbody></table>
          <p class="muted">A name you define on the sheet takes the place of a constant. σ is not a constant (it usually means stress); Stefan–Boltzmann is σ_SB.</p></Show>
        <Show when={tab() === "functions"}><table><tbody><For each={(lists()?.functions ?? []).filter(c => match(...c))}>{c => <tr onClick={() => ins(c[0].replace(/\(.*\)/, "()"))}><td class="sym">{c[0]}</td><td>{c[1]}</td></tr>}</For></tbody></table></Show>
      </div>
    </Dialog>
  );
});
