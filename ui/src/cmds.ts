// Commands shared by the ribbon, menus, keys and Tell Me.
import { act, call, serial, loadOut, out, selId, setBackstage, setEditId, setOut, setSelId, setZoom, toast, zoom, togglePane, S, shown, section } from "./store";
import { Kind, Out } from "./api";
import * as D from "./dialogs";
import { invoke } from "./api";
const invokeOut = (cmd: string, args: object) => invoke<Out | null>(cmd, args);
import { outs, ratio } from "./calc";

const GH = "https://github.com/Edgar-Mendonca/Datum-Calc";
/** Runs `then` once unsaved changes are saved or let go: New, Open, a pack or an update replaces the sheet. */
/** Edits still queued are applied first, so their changes count as unsaved. */
export const keep = async (then: (discarded?: boolean) => void) => { await serial(async () => {}); return out()?.dirty ? D.confirmClose(then) : then(); };
/** A table read from text or a file by the engine (tabin.rs). */
type TableIn = { cols: { name: string; unit: string; formula: string }[]; rows: string[][]; notes: string[]; caption?: string; source?: object };
/** A workbook with several sheets with values: the shell asks which (0.2.34). */
type Choose = { choose: string[]; path: string };
/** Where a new region goes: below the selected one (after the whole section of a folded heading), or at the end. */
const below = () => {
  if (!out()) return 0;
  const sec = section(selId()), i = S().regions.findIndex(r => r.id === sec[sec.length - 1]);
  return i >= 0 ? i + 1 : S().regions.length;
};
const STARTER: Record<Kind, string> = { math: "", text: "", check: "check ", solve: "solve x^2 = 2 for x in 0 .. 10", plot: "plot sin(x), cos(x) for x in 0 .. 2*pi", table: "", image: "", material: "", program: "s = 0\nfor i in 1 .. 10\n  s = s + i\nend" };

/** The textarea being edited, so symbol buttons can type into it. */
let field: HTMLTextAreaElement | null = null;
export const setField = (el: HTMLTextAreaElement | null) => { field = el; };
/** Where the cursor was when a region was last left: a symbol or function clicked in a pane goes there. */
let lastPos: { id: number; a: number; b: number } | null = null;
export const savePos = (id: number, a: number, b: number) => { lastPos = { id, a, b }; };
const frame = () => new Promise<void>(r => requestAnimationFrame(() => requestAnimationFrame(() => r())));
const TYPED: Kind[] = ["math", "check", "solve", "plot", "program", "text"];
/** Types text where the cursor is: in the line or table cell being edited, else in the selected line where its
 *  cursor was last left (or an empty selected line), else in a new math line below. A whole statement (`line`)
 *  goes on a new line unless the line being edited is empty. Clicks are typed one after another. */
let typing = Promise.resolve();
export const typeText = (t: string, back = 0, line = false) => (typing = typing.then(() => typeNow(t, back, line)));
const typeNow = async (t: string, back: number, line: boolean) => {
  const cell = document.activeElement instanceof HTMLInputElement && document.activeElement.closest(".teditor") ? document.activeElement : null;
  const live = () => !!field && document.body.contains(field);
  let f: HTMLInputElement | HTMLTextAreaElement | null = cell ?? (live() ? field : null);
  if (!f && out()) {
    const r = S().regions.find(x => x.id === selId());
    // A locked line is not typed into: the symbol goes on a new line below it.
    const resume = r && !r.lock && TYPED.includes(r.kind) && !line && (lastPos?.id === r.id || !r.text.trim());
    if (resume) { setEditId(r.id); await frame(); if (live() && lastPos?.id === r.id) field!.selectionStart = field!.selectionEnd = Math.min(lastPos.b, field!.value.length); }
    else { await C.insert("math"); await frame(); }
    f = live() ? field : null;
  } else if (f && !cell && line && f.value.trim()) { await C.insert("math"); await frame(); f = live() ? field : null; }
  if (!f) return toast("Select a line on the sheet, then click the symbol.");
  const a = f.selectionStart ?? f.value.length, b = f.selectionEnd ?? a;
  f.setRangeText(t, a, b, "end");
  if (back) f.selectionStart = f.selectionEnd = a + t.length - back;
  f.dispatchEvent(new Event("input", { bubbles: true }));
  f.focus();
};

export const C = {
  insert: async (kind: Kind, text?: string, data: unknown = null) => {
    if (!out()) return;
    const at = below();
    if (kind === "table" && !data) data = { cols: [{ name: "Q", unit: "m^3/h", formula: "" }, { name: "H", unit: "m", formula: "" }], rows: [["0", ""], ["", ""], ["", ""]] };
    if (await act({ Insert: { at, kind, text: text ?? STARTER[kind], data } })) { const r = S().regions[at]; if (r) { setSelId(r.id); if (kind !== "image" || !data) setEditId(r.id); } }
  },
  picture: async (src?: string) => {
    src = src ?? await call<string | null>("pick_image") ?? undefined;
    if (src && src.length > 5_500_000) return toast("Choose a picture smaller than 4 MB.");
    if (src) C.insert("image", "", { src, width: 60 });
  },
  /** A copy of the selected region below it, with its style, unit and data. */
  duplicate: async () => {
    const i = S().regions.findIndex(r => r.id === selId()); if (i < 0) return toast("Select a region first.");
    const r = S().regions[i], id = S().next_id;
    if (await act({ Batch: [{ Insert: { at: i + 1, kind: r.kind, text: r.text, data: r.data } }, { Set: { id, field: "style", value: r.style } }, { Set: { id, field: "unit", value: r.unit } }] })) setSelId(id);
  },
  /** A new math region above the selected one. */
  insertAbove: async () => {
    const i = Math.max(0, S().regions.findIndex(r => r.id === selId())), id = S().next_id;
    if (await act({ Insert: { at: i, kind: "math", text: "", data: null } })) { setSelId(id); setEditId(id); }
  },
  figures: (n: number) => act({ SheetSet: { field: "digits", value: n } }),
  del: () => { const id = selId(); if (!id) return toast("Select a region first."); const i = S().regions.findIndex(r => r.id === id); act({ Delete: { ids: [id] } }).then(ok => { if (ok) setSelId(S().regions[Math.min(i, S().regions.length - 1)]?.id ?? 0); }); },
  /** Up or down past the next region on the screen: a folded section moves as one, and moves past one as one. */
  move: (up: boolean) => {
    const id = selId(); if (!id) return;
    const ids = section(id), rs = S().regions, vis = shown(), k = vis.findIndex(r => r.id === id);
    const first = rs.findIndex(r => r.id === ids[0]), last = first + ids.length - 1;
    const other = vis[k + (up ? -1 : 1)];
    if (!other) return;
    const o = section(other.id), steps = up ? first - rs.findIndex(r => r.id === o[0]) : rs.findIndex(r => r.id === o[o.length - 1]) - last;
    if (steps > 0) act({ Batch: Array.from({ length: steps }, () => ({ Move: { ids, up } })) });
  },
  copy: async () => {
    const r = out()?.sheet.regions.find(x => x.id === selId());
    if (!r) return toast("Select a region first.");
    await navigator.clipboard?.writeText(r.text).catch(() => {});
    toast("Copied.", true);
  },
  paste: async (given?: string) => {
    const t = given ?? await navigator.clipboard?.readText().catch(() => "");
    if (!t) return toast("The clipboard has no text.");
    // Cells copied from a spreadsheet become a table: several lines with the same number of tabs on each
    // (text indented with tabs varies from line to line).
    const tabs = t.split(/\r?\n/).filter(l => l.trim()).map(l => (l.match(/\t/g) ?? []).length);
    if (tabs.length > 1 && tabs[0] > 0 && tabs.every(n => n === tabs[0])) return C.tableFrom(await call<TableIn>("table_text", { text: t }));
    const lines = t.split(/\r?\n/).map(l => l.trim()).filter(Boolean);
    const at = below();
    if (await act({ Batch: lines.map((l, k) => ({ Insert: { at: at + k, kind: /^check\b/.test(l) ? "check" : /[=]/.test(l) ? "math" : "text", text: l } })) })) setSelId(S().regions[at + lines.length - 1]?.id ?? 0);
  },
  /** A table region from parsed data, below the selection; what could not be read is said. */
  tableFrom: async (v: TableIn | null | undefined) => {
    if (!v) return;
    const at = below();
    // The source (file, sheet, cells, formulas) is kept with the table, so print and exports can say where it came from.
    if (await act({ Insert: { at, kind: "table", text: v.caption ?? "", data: { cols: v.cols, rows: v.rows, ...(v.source ? { source: v.source } : {}) } } })) {
      setSelId(S().regions[at]?.id ?? 0);
      toast(v.notes.length ? v.notes.join(" ") : `Read ${v.rows.length} row${v.rows.length === 1 ? "" : "s"} into a table.`, !v.notes.length);
    }
  },
  importTable: async () => {
    const v = await call<TableIn | Choose | null>("import_table", {});
    if (v && "choose" in v) D.pickSheet(v.choose, sheet => call<TableIn | null>("import_table", { path: v.path, sheet }).then(C.tableFrom));
    else C.tableFrom(v);
  },
  undo: async () => setOut(await serial(() => call<Out>("history", { redo: false }))),
  redo: async () => setOut(await serial(() => call<Out>("history", { redo: true }))),
  /** Saves; when the file changed elsewhere since it was opened (another window or program, or a recovered sheet), asks
   *  before writing over it (0.2.34). True when the sheet was saved. */
  save: async (asNew = false, force = false, then?: () => unknown): Promise<boolean> => {
    try {
      const o = await serial(() => invokeOut("save", { asNew, force }));
      if (o) { setOut(o); toast("Saved.", true); }
      return !!o;
    } catch (e) {
      const m = String(e);
      // After Save Anyway, what was waiting on the save (closing, opening another sheet) goes on.
      if (m.startsWith("The file on disk is not the version")) D.saveConflict(m, then);
      else toast(m);
      return false;
    }
  },
  open: (path: string | null = null) => keep(() => loadOut("open", { path }).then(o => { if (o?.notes?.length) D.damaged(o.notes); return o; })),
  newSheet: () => keep(() => loadOut("new_sheet")),
  pack: (id: string) => keep(() => loadOut("new_from_pack", { id })),
  template: (id: string) => keep(() => loadOut("new_from_template", { id })),
  /** The selected region's result ("19.61 kW"), to paste into a spreadsheet or a report. */
  copyResult: async () => {
    const o = outs().get(selId());
    const t = o?.check ? o.result : o?.value ? `${o.value}${o.unit ? ` ${o.unit}` : ""}` : "";
    if (!t) return toast("Select a region with a result first.");
    await navigator.clipboard?.writeText(t).catch(() => {});
    toast(`Copied ${t}`, true);
  },
  copyLatex: async () => { const o = outs().get(selId()); if (!o?.latex) return toast("Select a math region first."); await navigator.clipboard?.writeText(o.result_tex && !o.input ? `${o.latex} = ${o.result_tex}` : o.latex).catch(() => {}); toast("Copied as LaTeX.", true); },
  /** Inputs, results and checks as CSV (name, value, unit, kind, description). */
  csv: async () => {
    if (!out()) return;
    const q = (x: string) => /[",\n]/.test(x) ? `"${x.replace(/"/g, '""')}"` : x;
    const rows = [["Name", "Value", "Unit", "Kind", "Description"]];
    for (const r of S().regions.filter(r => !r.hide)) {
      const o = outs().get(r.id);
      if (!o) continue;
      if (o.check) rows.push([r.text.split("#")[0].replace(/^check\s*/, "").trim(), o.check.pass ? "PASS" : "FAIL", ratio(o.check.ratio, 3), "check", o.note]);
      else if (o.name && o.value && !o.error) rows.push([o.name, o.value, o.unit, r.style === "input" ? "input" : "result", o.note]);
      for (const d of o.defs ?? []) rows.push([d.name, d.value, d.unit, "table", ""]);
    }
    const path = await call<string | null>("save_file", { name: `${S().name}.csv`, data: rows.map(r => r.map(x => q(x ?? "")).join(",")).join("\r\n") + "\r\n" });
    if (path) toast(`Saved ${path}`, true);
  },
  print: () => { setEditId(0); setBackstage("print"); },
  units: (u: "SI" | "US") => act({ SheetSet: { field: "units", value: u } }),
  zoomIn: () => setZoom(Math.min(200, zoom() + 10)),
  zoomOut: () => setZoom(Math.max(50, zoom() - 10)),
  vars: () => togglePane("vars"),
  file: (page: string) => setBackstage(page),
  options: () => setBackstage("options"),
  github: (path = "") => call("open_url", { url: GH + path }),
};

/** Every command with a name, for Tell Me and the shortcut list. */
export const ALL_CMDS: [string, () => void, string?][] = [
  ["Insert math region", () => C.insert("math"), "Ctrl+M"], ["Insert text region", () => C.insert("text"), "Ctrl+T"], ["Insert check", () => C.insert("check")], ["Insert table", () => C.insert("table")], ["Table from a file (.xlsx, .csv)…", () => C.importTable()], ["Insert material (properties from the library)", () => C.insert("material")], ["Insert program (if, for, while)", () => C.insert("program")], ["Insert picture", () => C.picture()], ["Units list", () => D.unitsList()], ["Functions and constants", () => D.unitsList("functions")], ["Insert solve", () => C.insert("solve")], ["Insert plot", () => C.insert("plot")],
  ["Delete region", C.del, "Delete"], ["Duplicate region", C.duplicate, "Ctrl+D"], ["Insert above", C.insertAbove, "Ctrl+Shift+M"], ["3 significant figures", () => C.figures(3)], ["4 significant figures", () => C.figures(4)], ["5 significant figures", () => C.figures(5)], ["Move region up", () => C.move(true), "Alt+↑"], ["Move region down", () => C.move(false), "Alt+↓"],
  ["Copy", C.copy, "Ctrl+C"], ["Copy result", C.copyResult], ["Copy as LaTeX", C.copyLatex], ["Export CSV (inputs and results)", C.csv], ["Show numbers in equations", () => act({ SheetSet: { field: "subst", value: !out()?.sheet.subst } })], ["Polar form for complex values", () => act({ SheetSet: { field: "polar", value: !out()?.sheet.polar } })], ["Fractions (exact results)", () => act({ SheetSet: { field: "exact", value: !out()?.sheet.exact } })], ["Simplify, expand or factor an expression", () => typeText("simplify()", 1)], ["New from pack", () => C.file("new")], ["Paste", () => C.paste(), "Ctrl+V"], ["Undo", C.undo, "Ctrl+Z"], ["Redo", C.redo, "Ctrl+Y"],
  ["Save", () => C.save(), "Ctrl+S"], ["Save as", () => C.save(true)], ["Open", () => C.open(), "Ctrl+O"], ["New sheet", C.newSheet, "Ctrl+N"], ["Print / PDF", C.print, "Ctrl+P"],
  ["Title block", () => D.titleBlock()], ["SI units", () => C.units("SI")], ["US units", () => C.units("US")],
  ["Zoom in", C.zoomIn], ["Zoom out", C.zoomOut], ["Options", C.options], ["Check for updates", () => C.file("about")], ["Roadmap", () => C.file("roadmap")],
  ["Keyboard shortcuts", () => D.shortcuts(), "F1"], ["Getting started sheet", () => C.pack("getting-started")], ["Getting started summary", () => D.gettingStarted()], ["Glossary", () => D.glossary()],
  ["GitHub page", () => C.github()], ["Report an issue", () => C.github("/issues/new")],
];
