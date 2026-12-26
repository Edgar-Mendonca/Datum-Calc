// The calc sheet on screen: the page with its title block and regions, top to bottom.
// Click selects a region; double-click or Enter edits it; Esc or a click outside finishes.
import { ErrorBoundary, For, Index, Show, createEffect, createMemo, createResource, createSignal, onMount, onCleanup, on, untrack } from "solid-js";
import { MatLibrary, Material, Region, TableData } from "./api";
import { act, call, out, S, selId, setSelId, editId, setEditId, zoom, openMenu, toast, shown, foldedOver, lockRegions } from "./store";
export { shown };
import { C, setField, savePos } from "./cmds";
import * as D from "./dialogs";
import { Help } from "./help";
import { PAPERS } from "./print";
import { MathView, ImageView, outs } from "./calc";
import { Icon } from "./ui";

const MM = 96 / 25.4;
const PH: Record<string, string> = { math: "Q = 120 m^3/h", check: "check sigma <= sigma_allow", solve: "solve x^2 = 2 for x in 0 .. 10", plot: "plot f(x) for x in 0 .. 10", image: "Caption, such as Free-body diagram of the bracket", program: "f(x) =\n  if x < 0\n    return 0\n  end\n  return x" };
const KIND: Record<string, string> = { math: "Math", text: "Text", check: "Check", solve: "Solve", plot: "Plot", table: "Table", image: "Picture", material: "Material", program: "Program" };

const AUTO = typeof CSS !== "undefined" && CSS.supports("field-sizing", "content");
/** The region editor: a textarea that grows with its text and saves when it loses focus. */
const Editor = (p: { r: Region }) => {
  let el!: HTMLTextAreaElement;
  // The box grows with its text: by CSS (field-sizing) where the webview has it, which needs no layout of the whole
  // page on each key; else by measuring its height.
  const fit = () => { if (AUTO) return; el.style.height = "auto"; el.style.height = `${el.scrollHeight}px`; };
  let sent = p.r.text;
  const commit = () => { if (el.value !== sent) { sent = el.value; act({ Set: { id: p.r.id, field: "text", value: el.value } }); } };
  onMount(() => { el.value = p.r.text; fit(); setField(el); el.focus(); el.selectionStart = el.selectionEnd = el.value.length; });
  // Tab in a program: two spaces at the caret, or before each selected line; Shift+Tab takes up to two away.
  // The text goes in as typed text, so Ctrl+Z undoes it.
  const indent = (out: boolean) => {
    const v = el.value, a = el.selectionStart, z = el.selectionEnd;
    if (!out && a === z) { document.execCommand("insertText", false, "  ") || el.setRangeText("  ", a, z, "end"); fit(); return; }
    const from = v.lastIndexOf("\n", a - 1) + 1, to = z > a && v[z - 1] === "\n" ? z - 1 : (v.indexOf("\n", z) + 1 || v.length + 1) - 1;
    const lines = v.slice(from, to).split("\n");
    const next = lines.map(l => out ? l.replace(/^ {1,2}/, "") : "  " + l).join("\n");
    el.setSelectionRange(from, to);
    if (!document.execCommand("insertText", false, next)) el.setRangeText(next, from, to, "end");
    el.setSelectionRange(from, from + next.length); fit();
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === "F6") return; // F6 still moves between the window's areas
    e.stopPropagation();
    if (e.key === "Escape") { e.preventDefault(); commit(); setEditId(0); }
    else if (e.key === "Tab" && p.r.kind === "program") { e.preventDefault(); indent(e.shiftKey); } else if (e.key === "Enter" && !["text", "image", "program"].includes(p.r.kind) && !e.shiftKey) {
      // Enter ends an equation and starts the next one below it.
      e.preventDefault(); commit(); setEditId(0); C.insert(p.r.kind === "check" ? "check" : "math");
    } else if (e.key === "Enter" && e.ctrlKey) { e.preventDefault(); commit(); setEditId(0); }
  };
  return <textarea ref={el} class="redit" aria-label={`Edit the ${p.r.kind === "text" ? "text" : `${p.r.kind} line`}`} spellcheck={p.r.kind === "text"} rows="1" onInput={fit} onKeyDown={key}
    onBlur={e => { savePos(p.r.id, e.currentTarget.selectionStart, e.currentTarget.selectionEnd); commit(); if (editId() === p.r.id && !(e.relatedTarget as HTMLElement | null)?.closest(".top, .ribbon, .side, .lpane")) setEditId(0); }} placeholder={PH[p.r.kind] ?? "Text, a heading or a reference"} />;
};

/** The table editor: names, units and formulas over the cells. Edits stay local until it closes, so typing
 *  from cell to cell is not interrupted; Esc, Done or a click outside saves them as one change. */
const TableEditor = (p: { r: Region }) => {
  const start = (): TableData => {
    const d = p.r.data ?? {};
    const cols = Array.isArray(d.cols) && d.cols.length ? d.cols.map((c: any) => ({ name: String(c?.name ?? ""), unit: String(c?.unit ?? ""), formula: String(c?.formula ?? "") })) : [{ name: "x", unit: "", formula: "" }, { name: "y", unit: "", formula: "" }];
    const rows = Array.isArray(d.rows) && d.rows.length ? d.rows.map((r: any) => cols.map((_: unknown, j: number) => String(Array.isArray(r) ? r[j] ?? "" : ""))) : [["", ""], ["", ""], ["", ""]].map(r => cols.map((_: unknown, j: number) => r[j] ?? ""));
    return { cols, rows };
  };
  const [d, setD] = createSignal<TableData>(start());
  const [cap, setCap] = createSignal(p.r.text);
  let el!: HTMLDivElement, done = false;
  const commit = () => {
    if (done) return; done = true;
    const ops: object[] = [];
    if (JSON.stringify(d()) !== JSON.stringify(p.r.data)) ops.push({ Set: { id: p.r.id, field: "data", value: d() } });
    if (cap() !== p.r.text) ops.push({ Set: { id: p.r.id, field: "text", value: cap() } });
    if (ops.length) act({ Batch: ops });
    setEditId(0);
  };
  const col = (j: number, k: "name" | "unit" | "formula", v: string) => setD({ ...d(), cols: d().cols.map((c, i) => i === j ? { ...c, [k]: v } : c) });
  const cell = (i: number, j: number, v: string) => setD({ ...d(), rows: d().rows.map((r, a) => a === i ? r.map((x, b) => b === j ? v : x) : r) });
  const addRow = () => setD({ ...d(), rows: [...d().rows, d().cols.map(() => "")] });
  const addCol = () => setD({ cols: [...d().cols, { name: `c${d().cols.length + 1}`, unit: "", formula: "" }], rows: d().rows.map(r => [...r, ""]) });
  const delRow = () => d().rows.length > 1 && setD({ ...d(), rows: d().rows.slice(0, -1) });
  const delCol = () => d().cols.length > 1 && setD({ cols: d().cols.slice(0, -1), rows: d().rows.map(r => r.slice(0, -1)) });
  onMount(() => (el.querySelector("input") as HTMLInputElement | null)?.focus());
  const paste = async (e: ClipboardEvent) => {
    const text = e.clipboardData?.getData("text/plain") ?? "";
    const t = e.target as HTMLInputElement;
    if (!/[\t\n]/.test(text.trim()) || t.dataset.r === undefined) return;
    e.preventDefault();
    const v = await call<{ cols: { name: string; unit: string; formula: string }[]; rows: string[][]; notes: string[] }>("table_text", { text });
    if (!v) return;
    // A heading in the paste names the columns only of a table not yet set up: the starter Q, H or blank c1, c2 ….
    const starter = JSON.stringify(d().cols) === JSON.stringify([{ name: "Q", unit: "m^3/h", formula: "" }, { name: "H", unit: "m", formula: "" }]) && d().rows.every(r => r.every(c => !c.trim() || c === "0"));
    const blank = d().cols.every(c => /^c\d+$/.test(c.name) && !c.unit && !c.formula) && d().rows.every(r => r.every(c => !c.trim()));
    if ((starter || blank) && v.cols.some(c => !/^c\d+$/.test(c.name))) { setD({ cols: v.cols, rows: v.rows }); }
    else {
      const i0 = +(t.dataset.r ?? 0), j0 = +(t.dataset.c ?? 0);
      const w = Math.max(d().cols.length, j0 + (v.rows[0]?.length ?? 0)), h = Math.max(d().rows.length, i0 + v.rows.length);
      const cols = [...d().cols, ...Array.from({ length: w - d().cols.length }, (_, k) => ({ name: `c${d().cols.length + k + 1}`, unit: "", formula: "" }))];
      const rows = Array.from({ length: h }, (_, i) => Array.from({ length: w }, (_, j) => v.rows[i - i0]?.[j - j0] ?? d().rows[i]?.[j] ?? ""));
      setD({ cols, rows });
    }
    if (v.notes.length) toast(v.notes.join(" "));
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === "F6") return; // F6 still moves between the window's areas
    e.stopPropagation();
    if (e.key === "Escape") { e.preventDefault(); commit(); }
    else if (e.key === "Enter") {
      // Enter moves down a row (adding one at the bottom), as in a spreadsheet.
      e.preventDefault();
      const t = e.target as HTMLInputElement, i = +(t.dataset.r ?? -1), j = +(t.dataset.c ?? -1);
      if (i < 0) return;
      if (i + 1 >= d().rows.length) addRow();
      requestAnimationFrame(() => (el.querySelector(`input[data-r="${i + 1}"][data-c="${j}"]`) as HTMLInputElement | null)?.focus());
    }
  };
  return (
    <div class="teditor" ref={el} onKeyDown={key} onPaste={paste} onFocusOut={e => { const t = e.relatedTarget as HTMLElement | null; if (!t || (!el.contains(t) && !t.closest(".top, .ribbon, .side, .lpane"))) commit(); }}>
      <input class="tcapin" placeholder="Caption (optional), such as Pump curve from the data sheet" value={cap()} onInput={e => setCap(e.currentTarget.value)} />
      <table class="ctable edit">
        <thead>
          <tr><th class="rl">Name</th><Index each={d().cols}>{(c, j) => <th><input value={c().name} placeholder="name" aria-label={`Column ${j + 1} name`} onInput={e => col(j, "name", e.currentTarget.value)} /></th>}</Index></tr>
          <tr><th class="rl">Unit</th><Index each={d().cols}>{(c, j) => <th><input value={c().unit} placeholder="m^3/h" aria-label={`Column ${j + 1} unit`} onInput={e => col(j, "unit", e.currentTarget.value)} /></th>}</Index></tr>
          <tr><th class="rl">Formula</th><Index each={d().cols}>{(c, j) => <th><input value={c().formula} placeholder="typed values" aria-label={`Column ${j + 1} formula`} title="A formula fills the column from the columns to its left, such as rho*g*Q*H" onInput={e => col(j, "formula", e.currentTarget.value)} /></th>}</Index></tr>
        </thead>
        <tbody><Index each={d().rows}>{(r, i) => <tr><th class="rl">{i + 1}</th><Index each={r()}>{(x, j) => <td><input data-r={i} data-c={j} value={x()} aria-label={`${d().cols[j]?.name || `Column ${j + 1}`}, row ${i + 1}`} disabled={!!d().cols[j]?.formula.trim()} placeholder={d().cols[j]?.formula.trim() ? "ƒ" : ""} onInput={e => cell(i, j, e.currentTarget.value)} /></td>}</Index></tr>}</Index></tbody>
      </table>
      <div class="tbtns"><button class="btn sm" onClick={addRow}>+ Row</button><button class="btn sm" onClick={delRow}>− Row</button><button class="btn sm" onClick={addCol}>+ Column</button><button class="btn sm" onClick={delCol}>− Column</button>
        <span class="muted">Each column becomes a vector named by its heading. A cell without a unit takes the column's unit.</span><span class="grow" /><button class="btn sm pri" onClick={commit}>Done</button></div>
    </div>
  );
};

/** A short name from a material's name: the last plain word before any comma (Structural steel, EN S355 → steel),
 *  numbered when another material region on the sheet has it already (steel2). */
const shortName = (m: Material, self = 0) => {
  const base = (m.name.split(",")[0].split(/\s+/).reverse().find(w => /^[A-Za-z]+$/.test(w)) ?? "mat").toLowerCase().slice(0, 16);
  const taken = new Set(S().regions.filter(r => r.kind === "material" && r.id !== self).map(r => (r.data?.name ?? "") as string));
  let n = base, k = 1;
  while (taken.has(n)) n = `${base}${++k}`;
  return n;
};

/** The material picker: search the library, pick one, name it, choose typical, low or high values. Each change
 *  is kept in the sheet with the material's values, so the sheet reads the same when the library changes. */
const MaterialEditor = (p: { r: Region }) => {
  const [lib] = createResource(async () => JSON.parse((await call<string>("materials")) ?? "{}") as MatLibrary);
  const d = () => (p.r.data ?? {}) as { id?: string; name?: string; pick?: string; mat?: Material };
  // The material in use: the one kept in the sheet, or the library's for a region that names only its id.
  const cur = () => d().mat ?? lib()?.materials.find(x => x.id === d().id);
  const [q, setQ] = createSignal("");
  const [name, setName] = createSignal(d().name ?? "");
  const [pick, setPick] = createSignal(d().pick || "typical");
  const list = createMemo(() => { const w = q().toLowerCase().split(/\s+/).filter(Boolean); return (lib()?.materials ?? []).filter(m => { const t = `${m.name} ${m.syn.join(" ")} ${m.des} ${m.family}`.toLowerCase(); return w.every(x => t.includes(x)); }); });
  const families = () => [...new Set(list().map(m => m.family))];
  const save = (m: Material | undefined, n: string, pk: string) => {
    const sources = m ? Object.fromEntries(Object.values(m.props).map(v => [v[2], lib()?.sources[v[2]]?.title ?? v[2]])) : {};
    act({ Set: { id: p.r.id, field: "data", value: { id: m?.id ?? "", name: n, pick: pk, mat: m ?? null, sources } } });
  };
  // A name still as suggested for the last material follows the new one (steel → aluminium); one typed is kept.
  const choose = (m: Material) => { const old = cur(); const n = !name().trim() || (old && name().trim() === shortName(old, p.r.id)) ? shortName(m, p.r.id) : name().trim(); setName(n); save(m, n, pick()); };
  return (
    <div class="matedit" onMouseDown={e => e.stopPropagation()}>
      <div class="matbar">
        <label>Name <input class="matname" value={name()} placeholder="steel" onInput={e => setName(e.currentTarget.value)} onChange={() => save(cur(), name().trim(), pick())} /></label>
        <label>Values <select value={pick()} onChange={e => { setPick(e.currentTarget.value); save(cur(), name().trim(), e.currentTarget.value); }}><option value="typical">typical (middle of the range)</option><option value="low">low end</option><option value="high">high end</option></select></label>
        <span class="grow" /><button class="btn sm pri" onClick={() => setEditId(0)}>Done</button>
      </div>
      <input class="find" placeholder="Search 250 materials: S355, 6061, nylon, oak, alumina…" value={q()} onInput={e => setQ(e.currentTarget.value)} />
      <div class="matlist">
        <Show when={lib()} fallback={<span class="muted">Loading the library…</span>}>
          <For each={families()}>{f => <><h3>{f}</h3><For each={list().filter(m => m.family === f)}>{m =>
            <button classList={{ on: d().id === m.id }} onClick={() => choose(m)}><b>{m.name}</b><Show when={m.des || m.syn.length}><span class="muted"> · {[m.des, ...m.syn].filter(Boolean).join(", ")}</span></Show></button>}</For></>}</For>
          <Show when={!list().length}><span class="muted">No material matches “{q()}”.</span></Show>
        </Show>
      </div>
      <p class="muted small">From Datum Atlas: typical ranges for generic grades, still being referenced. For design, check the standard or the supplier's datasheet.</p>
    </div>
  );
};

/** Picture size choices for the Format tab. */
export const pickPicture = async (id: number) => { const src = await call<string | null>("pick_image"); if (src) act({ Set: { id, field: "data", value: { ...(S().regions.find(r => r.id === id)?.data ?? {}), src } } }); };

const RegionView = (p: { r: Region }) => {
  const editing = () => editId() === p.r.id;
  const empty = () => <div class="rtxt"><span class="muted">Empty {KIND[p.r.kind].toLowerCase()} region: double-click to type.</span></div>;
  return (
    <div class={`region k-${p.r.kind}`} classList={{ sel: selId() === p.r.id, editing: editing(), [`s-${p.r.style}`]: !!p.r.style, hiddenp: !!p.r.hide, folded: !!p.r.fold, locked: !!p.r.lock }} data-id={p.r.id}
      onMouseDown={e => { if (!editing()) { e.preventDefault(); setSelId(p.r.id); (document.querySelector(".cpage") as HTMLElement | null)?.focus(); } }}
      onDblClick={() => { setSelId(p.r.id); setEditId(p.r.id); }}
      onContextMenu={e => { if (editing()) return; setSelId(p.r.id); openMenu(e, [
        { label: "Edit", keys: "Enter", off: !!p.r.lock, run: () => setEditId(p.r.id) }, "-",
        { label: "Copy Result", run: C.copyResult, off: !outs().get(p.r.id)?.value && !outs().get(p.r.id)?.check }, { label: "Copy as LaTeX", run: C.copyLatex, off: !outs().get(p.r.id)?.latex }, { label: "Copy Text", keys: "Ctrl+C", run: C.copy }, "-",
        { label: "Insert Math Below", run: () => C.insert("math") }, { label: "Insert Text Below", run: () => C.insert("text") }, "-",
        { label: "Mark as Input", on: p.r.style === "input", off: !!p.r.lock, run: () => act({ Set: { id: p.r.id, field: "style", value: p.r.style === "input" ? "" : "input" } }) },
        { label: "Hide in Print", on: !!p.r.hide, run: () => act({ Set: { id: p.r.id, field: "hide", value: !p.r.hide } }) },
        { label: p.r.lock ? "Unlock" : "Lock", icon: "lock", on: !!p.r.lock, run: () => lockRegions([p.r.id], !p.r.lock) },
        { label: "Slider", on: !!p.r.data?.slider, off: !!p.r.lock || (!p.r.data?.slider && !outs().get(p.r.id)?.input), run: () => act({ Slider: { id: p.r.id, on: !p.r.data?.slider } }) },
        { label: "Move Up", keys: "Alt+↑", off: !!p.r.lock, run: () => C.move(true) }, { label: "Move Down", keys: "Alt+↓", off: !!p.r.lock, run: () => C.move(false) }, { label: "Delete", keys: "Delete", icon: "del", off: !!p.r.lock, run: C.del },
      ]); }}>
      <span class="rtag">{KIND[p.r.kind]}{p.r.hide ? " · hidden in print" : ""}{p.r.lock ? " · locked" : ""}</span>
      <Show when={p.r.lock}><span class="lockmark" title="Locked: right-click › Unlock to change it" aria-label="locked"><Icon n="lock" /></span></Show>
      <Show when={p.r.kind === "text" && (p.r.style === "heading" || p.r.style === "subheading")}>
        <button class="foldbtn" title={p.r.fold ? "Show this section" : "Fold this section away (it still prints)"} onMouseDown={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); if (!p.r.fold) setSelId(p.r.id); act({ Set: { id: p.r.id, field: "fold", value: !p.r.fold } }); }}>{p.r.fold ? "▸" : "▾"}</button>
      </Show>
      <Show when={editing()} fallback={
        p.r.kind === "image" ? <ImageView r={p.r} />
          : p.r.kind === "table" || p.r.kind === "material" ? <MathView r={p.r} />
          : !p.r.text.trim() ? empty()
          : p.r.kind === "text" ? <div class="rtxt">{p.r.text}</div>
          : <MathView r={p.r} />}>
        <Show when={p.r.kind !== "material"} fallback={<><MaterialEditor r={p.r} /><MathView r={p.r} /></>}>
        <Show when={p.r.kind === "table"} fallback={<>
          <Show when={p.r.kind === "image"}><ImageView r={p.r} /><div class="imgbtns"><button class="btn sm" onMouseDown={e => e.preventDefault()} onClick={() => pickPicture(p.r.id)}>Choose picture…</button><span class="muted">Type the caption below.</span></div></Show>
          <Editor r={p.r} />
          <Show when={outs().get(p.r.id)?.error}>{e => <div class="rerr live"><span class="ico">⚠</span>{e().msg}</div>}</Show>
        </>}><TableEditor r={p.r} /></Show>
        </Show>
      </Show>
    </div>
  );
};

const TitleBlockView = () => {
  const t = () => S().title;
  const F = (q: { l: string; v: string; w?: number; c?: string }) => <div class={`tbf ${q.c ?? ""}`} style={{ "grid-column": `span ${q.w ?? 1}` }}><small>{q.l}</small><span>{q.v || "—"}</span></div>;
  return (
    <div class="tblock" title="Click to edit the title block" onClick={() => D.titleBlock()}>
      <div class="tblogo">{t().logo ? <img src={t().logo} alt="" /> : <b>{t().company || "Company"}</b>}</div>
      <F l="Project" v={t().project} w={3} /><F l="Calc no." v={t().number} c="end" />
      <F l="Title" v={t().title || S().name} w={4} c="end" />
      <F l="By" v={t().by} c="last" /><F l="Checked" v={t().checked} c="last" /><F l="Date" v={t().date} c="last" /><F l="Rev" v={t().rev} c="last end" />
    </div>
  );
};

export const SheetView = () => {
  let page!: HTMLDivElement;
  const width = () => (PAPERS.find(p => p[0] === S().page.paper) ?? PAPERS[0])[1] * MM;
  // At 100 % or less the page shrinks to the window's width, so a small window shows all of it without scrolling sideways.
  const [room, setRoom] = createSignal(0);
  const scale = () => { const z = zoom() / 100; return z <= 1 && room() > 0 ? Math.min(z, Math.max(0.5, (room() - 24) / width())) : z; };
  const key = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey) return;
    const rs = shown(), i = rs.findIndex(r => r.id === selId());
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (e.altKey) return C.move(e.key === "ArrowUp");
      const j = Math.max(0, Math.min(rs.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)));
      if (rs[j]) setSelId(rs[j].id);
    } else if ((e.key === "Enter" || e.key === "F2") && i >= 0) { e.preventDefault(); setEditId(rs[i].id); }
    else if (e.key === "Delete" && i >= 0) { e.preventDefault(); C.del(); }
  };
  // A region chosen elsewhere (the checks list, an error) inside a folded section: unfold the section.
  createEffect(on(selId, id => { const over = untrack(() => foldedOver(id)); if (over.length) act({ Batch: over.map(r => ({ Set: { id: r.id, field: "fold", value: false } })) }); }));
  // Keep the selected region in view.
  createEffect(() => { const id = selId(); out(); queueMicrotask(() => page?.querySelector(`[data-id="${id}"]`)?.scrollIntoView({ block: "nearest" })); });
  return (
    <div class="canvas" ref={el => { const ro = new ResizeObserver(() => setRoom(el.clientWidth)); ro.observe(el); onCleanup(() => ro.disconnect()); }} onMouseDown={e => { if (e.target === e.currentTarget) setEditId(0); }}>
      <div class="pagewrap" style={{ zoom: scale() }}>
        <div class="cpage" ref={page} tabindex="0" role="group" aria-label="Calc sheet: the arrow keys move between lines, Enter edits one" onKeyDown={key} style={{ width: `${width()}px`, padding: `${S().page.margins[0] * MM}px ${S().page.margins[1] * MM}px ${S().page.margins[2] * MM}px ${S().page.margins[3] * MM}px` }}>
          <TitleBlockView />
          <Show when={S().regions.length} fallback={
            <div class="cempty">
              <h3>An empty calc sheet <Help k="page" /></h3>
              <p>Write the calculation from top to bottom: an equation per line with its units, text for headings and references, and checks against your limits.</p>
              <p><button class="btn pri" onClick={() => C.insert("math")}>Math region</button> <button class="btn" onClick={() => C.insert("text")}>Text region</button> <button class="btn" onClick={() => C.insert("check")}>Check</button></p>
            </div>}>
            <For each={shown()}>{r => <ErrorBoundary fallback={e => <div class="region rerr" data-id={r.id} onClick={() => setSelId(r.id)}><span class="ico">⚠</span>This region could not be shown ({String(e).slice(0, 120)}). Its text is kept: select it and press Enter to edit it.</div>}><RegionView r={r} /></ErrorBoundary>}</For>
          </Show>
        </div>
      </div>
    </div>
  );
};
