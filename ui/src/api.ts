// Calls into the Rust shell and the shapes it returns.
declare global {
  interface Window { __TAURI__?: { core: { invoke: (cmd: string, args?: object) => Promise<any> }; event: { listen: (e: string, f: (x: { payload: any }) => void) => Promise<() => void> } } }
}

export const invoke = <T = any>(cmd: string, args?: object): Promise<T> =>
  window.__TAURI__ ? window.__TAURI__.core.invoke(cmd, args) : Promise.reject("Datum Calc must run inside its desktop window.");
export const listen = (e: string, f: (p: any) => void) => window.__TAURI__?.event.listen(e, x => f(x.payload));

export type Kind = "math" | "text" | "check" | "solve" | "plot" | "table" | "image" | "material" | "program";
export interface Region { id: number; kind: Kind; text: string; unit: string; style: string; data: any; hide?: boolean; lock?: boolean; fold?: boolean }
export interface TitleBlock { project: string; number: string; title: string; by: string; checked: string; date: string; rev: string; company: string; client: string; logo: string }
export interface Sheet {
  format: number; name: string; title: TitleBlock; page: { paper: string; margins: [number, number, number, number] }; prefer?: string[]; units: "SI" | "US"; digits: number; subst: boolean; polar: boolean; exact: boolean;
  regions: Region[]; next_id: number; ui: any;
}
export interface Out { sheet: Sheet; calc: SheetOut; path: string | null; dirty: boolean; undo: boolean; redo: boolean; rev: number; notes?: string[] }
export interface Options { autosave: number; beta: boolean; theme: string; openLast: boolean; units: string; digits: number; paper: string; company: string; by: string; logo: string; client: string; checked: string; number: string; textSize?: number; prefer?: string[] }

export interface CheckOut { pass: boolean; ratio: number | null; lhs: string; rhs: string; op: string }
export interface SliderOut { lo: number; hi: number; step: number; value: number; unit: string }
export interface ContourOut { xs: number[]; ys: number[]; z: number[]; xlabel: string; xunit: string; ylabel: string; yunit: string; zlabel: string; zunit: string; levels: number[]; lines: number[][]; caption: string }
export interface PlotOut { xs: number[]; xlabel: string; xunit: string; series: { label: string; ys: number[]; xs?: number[]; points?: boolean }[]; yunit: string; logx?: boolean }
export interface RegionOut {
  id: number; latex: string; result_tex: string; result: string; value: string; unit: string; name: string; input: boolean;
  error: { msg: string; from: number; to: number } | null; warn: string; status?: string; check: CheckOut | null; plot: PlotOut | null; contour?: ContourOut | null; slider?: SliderOut | null; units: string[]; note: string; subst_tex: string;
  table: TableOut | null; defs: VarOut[]; material?: MatOut | null;
}
export interface MatOut { title: string; family: string; des: string; notes: string; pick: string; draft: boolean; basis: string; rows: { tex: string; what: string; value: string; unit: string; range: string; source: string }[]; sources: string[] }
export interface Material { id: string; name: string; family: string; syn: string[]; des: string; status: string; notes: string; props: Record<string, [number, number, string]> }
export interface MatLibrary { from: string; sources: Record<string, { title: string; kind: string; note: string }>; materials: Material[] }
export interface VarOut { name: string; tex: string; value: string; unit: string; id: number }
/** The checks counted once by the engine (0.2.33): print, exports and the window all show this. */
export interface Summary { checks: number; pass: number; fail: number; not_worked: number; hidden: number; errors: number; ok: boolean; text: string; ids: number[] }
export interface SheetOut { regions: RegionOut[]; vars: VarOut[]; checks: number; failed: number; errors: number; summary: Summary }
export interface Lists { units: [string, string, string, string][]; aliases?: string[]; constants: [string, string][]; functions: [string, string][]; groups: [string, [string, string][]][] }
export interface TableOut { cols: { name: string; tex: string; unit: string; formula: string; cells: string[]; error: string }[]; rows: number; source?: string }
export interface TableData { cols: { name: string; unit: string; formula: string }[]; rows: string[][] }
export interface PackCard { id: string; name: string; field: string; desc: string; checks: number; regions: number; scope?: string; preliminary?: boolean }
