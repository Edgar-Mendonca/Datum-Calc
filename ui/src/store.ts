// Window state: the open sheet, the selected region, panels, messages, menus and dialogs.
import { createSignal, batch, JSX } from "solid-js";
import { invoke, Out, Options, Region } from "./api";

export const [out, setOutRaw] = createSignal<Out | null>(null);
export const [tick, setTick] = createSignal(0);
/** Regions (and their results) that did not change keep the objects they had, so the window redraws only what changed:
 *  after an edit the engine sends the whole sheet again, and a 1,000-region sheet took most of a second to rebuild. */
const text = new WeakMap<object, string>();
const json = (x: object) => { let t = text.get(x); if (t === undefined) { t = JSON.stringify(x); text.set(x, t); } return t; };
const keep = <T extends object>(prev: T[] | undefined, next: T[], key: (x: T) => string | number): T[] => {
  if (!prev) return next;
  const old = new Map(prev.map(x => [key(x), x]));
  return next.map(x => { const y = old.get(key(x)); return y && json(y) === json(x) ? y : x; });
};
export const setOut = (o: Out | null | undefined) => {
  if (!o) return;
  const p = out();
  if (p) {
    o.sheet.regions = keep(p.sheet.regions, o.sheet.regions, r => r.id);
    o.calc.regions = keep(p.calc.regions, o.calc.regions, r => r.id);
    o.calc.vars = keep(p.calc.vars, o.calc.vars, v => v.name);
  }
  batch(() => { setOutRaw(o); setTick(t => t + 1); });
};
export const S = () => out()!.sheet;

/** While true, folded sections are shown (exports draw the plots in them). */
export const [unfoldAll, setUnfoldAll] = createSignal(false);
const level = (r: Region) => r.kind === "text" ? (r.style === "heading" ? 1 : r.style === "subheading" ? 2 : 0) : 0;
/** The regions on the screen: those under a folded heading are left out until the next heading of its level. */
export const shown = () => {
  const res: Region[] = [];
  let folded = 0;
  for (const r of S().regions) {
    const l = level(r);
    if (!unfoldAll() && folded && (l === 0 || l > folded)) continue;
    folded = l && r.fold ? l : 0;
    res.push(r);
  }
  return res;
};
/** The folded headings a region is under (empty when it is on the screen). */
export const foldedOver = (id: number) => {
  const rs = S().regions, i = rs.findIndex(r => r.id === id), over: Region[] = [];
  let need = 3;
  for (let j = i - 1; j >= 0 && need > 1; j--) { const l = level(rs[j]); if (l && l < need) { if (rs[j].fold) over.push(rs[j]); need = l; } }
  return over;
};
/** A folded heading's section: the heading and the regions under it, as ids. */
export const section = (id: number) => {
  const rs = S().regions, i = rs.findIndex(r => r.id === id), r = rs[i];
  if (i < 0 || !r.fold || !level(r)) return [id];
  let j = i + 1;
  while (j < rs.length && (level(rs[j]) === 0 || level(rs[j]) > level(r))) j++;
  return rs.slice(i, j).map(x => x.id);
};
/** auto, light or dark; auto follows Windows. */
export const [theme, setThemeRaw] = createSignal("auto");
const darkMq = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;
/** The window's text size (Options › Text size): the whole window scales by the webview's own zoom (not CSS zoom,
 *  which would shift every menu and popup placed from the pointer, and enlarge printed pages). */
export const applyTextSize = (n = opts().textSize ?? 100) => { invoke("text_size", { n: n || 100 }).catch(() => {}); };
/** Tells a screen reader something: the polite live region at the end of the window reads it out. */
export const [said, setSaid] = createSignal("");
export const announce = (t: string) => { setSaid(""); queueMicrotask(() => setSaid(t)); };
export const applyTheme = () => { document.documentElement.dataset.theme = theme() === "auto" ? (darkMq?.matches ? "dark" : "light") : theme(); setThemeTick(t => t + 1); };
export const [themeTick, setThemeTick] = createSignal(0);
darkMq?.addEventListener("change", () => theme() === "auto" && applyTheme());
export const setTheme = (t: string) => { setThemeRaw(t); applyTheme(); setOpts({ ...opts(), theme: t }); invoke("set_options", { opts: opts() }).catch(() => {}); };
export const [opts, setOpts] = createSignal<Options>({ autosave: 5, beta: false, theme: "auto", openLast: false, units: "SI", digits: 4, paper: "A4", company: "", by: "", logo: "", client: "", checked: "", number: "auto" });

export const [backstage, setBackstage] = createSignal<string | null>("home");
export const [tab, setTab] = createSignal("home");
/** The selected region (its id), and the one being edited. */
export const [selId, setSelId] = createSignal(0);
const [editId, setEditIdRaw] = createSignal(0);
export { editId };
/** Lock or unlock regions in one step (0.2.31). A region open for editing is finished first (Esc or Done), so
 *  nothing typed in it after the lock is lost. */
export const lockRegions = async (ids: number[], on: boolean) => {
  if (on && ids.includes(editId())) { toast("Finish editing this region first (Esc or Done), then lock it."); return false; }
  return ids.length ? act(ids.length === 1 ? { Set: { id: ids[0], field: "lock", value: on } } : { Batch: ids.map(id => ({ Set: { id, field: "lock", value: on } })) }) : false;
};
/** Edit a region (0 for none); a locked one says so instead (0.2.31). */
export const setEditId = (id: number) => {
  if (id && out()?.sheet.regions.find(r => r.id === id)?.lock) { toast("This region is locked: unlock it to change it (right-click › Unlock)."); return; }
  setEditIdRaw(id);
};
export const [zoom, setZoom] = createSignal(100);
/** A value kept on this computer between sessions (window conveniences only, never the sheet). */
export const kept = <T,>(key: string, first: T) => {
  let v = first;
  try { const s = localStorage.getItem(key); if (s !== null) v = JSON.parse(s) as T; } catch { /* no storage */ }
  const [get, put] = createSignal<T>(v);
  return [get, (x: T) => { put(() => x); try { localStorage.setItem(key, JSON.stringify(x)); } catch { /* no storage */ } }] as const;
};
/** The pane beside the sheet, chosen in the sidebar (0.2.24, as in Datum Flow and Mesh): the calculation's steps,
 *  its variables, its checks, or the symbols, functions and units to type. Clicking the open one closes it. */
export type Pane = "steps" | "vars" | "checks" | "symbols" | "functions" | "units";
const [paneKept, setPaneKept] = kept<Pane | null>("pane", "steps");
export const [paneW, setPaneW] = kept("pane-w", 300);
/** A small window (under 1100 px wide): the pane opens over the sheet instead of beside it, and starts closed. */
const narrowQ = typeof matchMedia === "function" ? matchMedia("(max-width: 1100px)") : null;
export const [narrow, setNarrow] = createSignal(!!narrowQ?.matches);
export const [pane, setPaneNow] = createSignal<Pane | null>(narrowQ?.matches ? null : paneKept());
narrowQ?.addEventListener("change", e => { setNarrow(e.matches); setPaneNow(e.matches ? null : paneKept()); });
/** Opens a pane (or closes it when it is the open one); a wide window remembers it for next time. */
let lastPane: Pane = paneKept() ?? "steps";
export const togglePane = (k: Pane, open = false) => { const v = pane() === k && !open ? null : k; if (v) lastPane = v; setPaneNow(v); if (!narrow()) setPaneKept(v); };
/** Ctrl+B: hides the pane, or shows the one used last. */
export const flipPane = () => togglePane(pane() ?? lastPane, !pane());

// ---------- editing ----------
/** Edits, undo and redo are worked out off the window's thread: they go one at a time, in the order made. While one
 *  takes longer than a moment, the status bar says Working out…. */
let chain: Promise<unknown> = Promise.resolve();
let pending = 0;
export const [busy, setBusy] = createSignal(false);
export const serial = <T>(f: () => Promise<T>): Promise<T> => {
  pending++;
  const slow = window.setTimeout(() => setBusy(true), 300);
  const r = chain.then(f, f);
  chain = r.catch(() => {}).finally(() => { clearTimeout(slow); if (--pending === 0) setBusy(false); });
  return r;
};
export const act = async (op: object, quiet = false): Promise<boolean> => {
  try { setOut(await serial(() => invoke<Out>("apply", { op }))); return true; }
  catch (e) { if (!quiet) toast(String(e)); return false; }
};
/** A slider being dragged: the sheet worked out with the change, which is made only on letting go. */
export const preview = async (op: object) => { try { setOut(await serial(() => invoke<Out>("preview", { op }))); } catch { /* letting go makes the edit, which says what is wrong */ } };
export const call = async <T = any>(cmd: string, args?: object): Promise<T | undefined> => {
  try { return await invoke<T>(cmd, args); } catch (e) { toast(String(e)); return undefined; }
};
export const loadOut = async (cmd: string, args?: object) => { const o = await serial(() => call<Out | null>(cmd, args)); if (o) { setOut(o); setBackstage(null); setSelId(o.sheet.regions[0]?.id ?? 0); setEditId(0); } return o; };

// ---------- messages, menus, dialogs ----------
export const [msg, setMsg] = createSignal<{ text: string; ok: boolean } | null>(null);
let timer = 0;
export const toast = (text: string, ok = false) => { setMsg({ text, ok }); announce(text); clearTimeout(timer); timer = window.setTimeout(() => setMsg(null), ok ? 3000 : 7000); };
export type Item = { label: string; run?: () => void; keys?: string; off?: boolean; on?: boolean; sub?: Item[]; icon?: string } | "-";
export const [menu, setMenu] = createSignal<{ x: number; y: number; items: Item[] } | null>(null);
export const openMenu = (e: MouseEvent | { x: number; y: number }, items: Item[]) => {
  if ("preventDefault" in e) e.preventDefault();
  const r = (e as MouseEvent).currentTarget instanceof HTMLElement && (e as MouseEvent).type === "click" ? ((e as MouseEvent).currentTarget as HTMLElement).getBoundingClientRect() : null;
  setMenu({ x: r ? r.left : (e as MouseEvent).clientX ?? (e as any).x, y: r ? r.bottom + 2 : (e as MouseEvent).clientY ?? (e as any).y, items });
};
export const [dialogs, setDialogs] = createSignal<(() => JSX.Element)[]>([]);
export const openDialog = (d: () => JSX.Element) => setDialogs(v => [...v, d]);
export const closeDialog = () => setDialogs(v => v.slice(0, -1));
