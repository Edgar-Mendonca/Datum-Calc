// Datum Calc window: layout, sidebar, status bar, keyboard shortcuts, startup and recovery.
import { render } from "solid-js/web";
import { ErrorBoundary, For, Show, onMount } from "solid-js";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "@fontsource/ibm-plex-sans/latin-700.css";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-mono/latin-500.css";
import "@fontsource/ibm-plex-mono/latin-600.css";
import "./styles.css";
import { invoke, listen, Out, Options } from "./api";
import { out, setOut, busy, backstage, setBackstage, setOpts, opts, dialogs, call, zoom, setZoom, openDialog, toast, setThemeRaw, applyTheme, editId, pane, togglePane, flipPane, Pane } from "./store";
import { C } from "./cmds";
import { TitleBar, Ribbon, palette, toggleRibbon } from "./ribbon";
import { Backstage, update, checkUpdate } from "./backstage";
import { SheetView } from "./sheet";
import { SidePane } from "./panes";
import { Menu, Toast, Icon, Dialog } from "./ui";
import * as D from "./dialogs";

/** The sidebar (0.2.24, as in Datum Flow and Mesh): the panes beside the sheet, then the title block and printing. */
const PANES: [Pane, string, string, string][] = [
  ["steps", "steps", "Steps", "The calculation in order: click a line to go to it"], ["vars", "vars", "Variables", "Every name with its value and where it is used"],
  ["checks", "check", "Checks", "Every check with its utilisation, and the lines with errors"], ["symbols", "sym", "Symbols", "Operators, Greek letters, complex numbers and constants to type"],
  ["functions", "fx", "Functions", "Every function by field, to type into the selected line"], ["units", "ruler", "Units", "Units by kind, to type after a number"],
];
const Side = () => {
  const badge = (k: Pane) => k === "checks" ? (out()?.calc.failed || out()?.calc.errors || 0) : 0;
  return (
    <nav class="side" aria-label="Panes">
      <For each={PANES}>{([k, i, l, t]) => <button classList={{ on: pane() === k }} aria-pressed={pane() === k} onClick={() => togglePane(k)} title={`${l}: ${t}`}><Icon n={i} /><span>{l}</span><Show when={badge(k)}><i class="sbadge">{badge(k)}</i></Show></button>}</For>
      <hr />
      <button onClick={() => D.titleBlock()} title="Setup: the title block"><Icon n="setup" /><span>Setup</span></button>
      <button onClick={() => C.print()} title="Print or save as PDF"><Icon n="print" /><span>Print</span></button>
    </nav>
  );
};

const Status = () => (
  <footer class="status">
    <span>{busy() ? "Working out…" : "Ready"}</span>
    <span class="muted">{out() ? `${out()!.sheet.regions.length} regions · ${out()!.sheet.units} units · ${out()!.sheet.page.paper}` : ""}</span>
    <Show when={out()?.calc.checks}><span classList={{ late: !!out()?.calc.failed }}>{out()!.calc.checks - out()!.calc.failed}/{out()!.calc.checks} checks pass</span></Show>
    <Show when={out()?.calc.errors}><span class="late">{out()!.calc.errors} with errors</span></Show>
    <span class="grow" />
    <button onClick={C.zoomOut}>−</button><input class="zoom" type="range" min="50" max="200" step="10" value={zoom()} onInput={e => setZoom(+e.currentTarget.value)} /><button onClick={C.zoomIn}>+</button><span class="muted">{zoom()} %</span>
  </footer>
);

const App = () => {
  onMount(async () => {
    try {
      const o = await invoke<Options>("options"); setOpts(o); setThemeRaw(o.theme || "auto"); applyTheme();
      setOut(await invoke<Out>("state"));
      const start = await invoke<string | null>("startup_file");
      if (start) await call("open", { path: start }).then(r => { if (r) { setOut(r as Out); setBackstage(null); } });
      const rec = await invoke<{ name: string; saved: string; id: string } | null>("recovery");
      if (rec) openDialog(() => (
        <Dialog title="Recover unsaved work?" okText="Recover" cancel="Discard" no={() => { call("recover", { keep: false, id: rec.id }); }} ok={async () => { const r = await call<Out>("recover", { keep: true, id: rec.id }); if (r) { setOut(r); setBackstage(null); } }}>
          <p>Datum Calc closed before “{rec.name}” was saved. A copy from {rec.saved} was kept.</p>
        </Dialog>
      ));
      checkUpdate(true);
      setInterval(() => { if (opts().autosave > 0) invoke("autosave").catch(() => {}); }, Math.max(1, opts().autosave) * 60000);
      listen("close-requested", () => D.confirmClose(() => invoke("quit")));
    } catch (e) { toast(String(e)); }
  });
  /** Paste outside an editor: a picture becomes a picture region, text becomes regions (one per line). */
  const paste = (e: ClipboardEvent) => {
    const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement;
    if (typing || backstage() || editId() || dialogs().length || !out()) return;
    const img = [...(e.clipboardData?.items ?? [])].find(i => i.type.startsWith("image/"))?.getAsFile();
    e.preventDefault();
    if (img) { const fr = new FileReader(); fr.onload = () => C.picture(String(fr.result)); fr.readAsDataURL(img); return; }
    const t = e.clipboardData?.getData("text/plain");
    if (t) C.paste(t);
  };
  const keys = (e: KeyboardEvent) => {
    const ctrl = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    if (dialogs().length) return;
    const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement;
    if ((ctrl && k === "k") || (e.altKey && k === "q")) { e.preventDefault(); palette(); }
    else if (ctrl && k === "s") { e.preventDefault(); C.save(e.shiftKey); }
    else if (ctrl && k === "o") { e.preventDefault(); C.open(null); }
    else if (ctrl && k === "n") { e.preventDefault(); setBackstage("home"); }
    else if (ctrl && k === "p") { e.preventDefault(); C.print(); }
    else if (ctrl && e.shiftKey && k === "m" && out()) { e.preventDefault(); C.insertAbove(); }
    else if (ctrl && k === "m" && out()) { e.preventDefault(); C.insert("math"); }
    else if (ctrl && k === "d" && out() && !typing && !backstage()) { e.preventDefault(); C.duplicate(); }
    else if (ctrl && k === "t" && out()) { e.preventDefault(); C.insert("text"); }
    else if (ctrl && k === "z" && !typing) { e.preventDefault(); C.undo(); }
    else if (ctrl && k === "y" && !typing) { e.preventDefault(); C.redo(); }
    else if (ctrl && k === "c" && !typing && !backstage() && !editId()) { e.preventDefault(); C.copy(); }

    else if (ctrl && k === "b" && out() && !backstage()) { e.preventDefault(); flipPane(); }
    else if (e.key === "F1" && ctrl) { e.preventDefault(); toggleRibbon(); }
    else if (e.key === "F1") { e.preventDefault(); D.shortcuts(); }
    else if (e.key === "Escape" && backstage() && out()) setBackstage(null);
  };
  return (
    <div class="app" ref={() => { document.addEventListener("keydown", keys); document.addEventListener("paste", paste); }}>
      <TitleBar update={update()?.available ? update()!.latest : null} />
      <Ribbon />
      <main class="work">
        <Side />
        <div class="content"><Show when={out()}>
          <ErrorBoundary fallback={<aside class="lpane"><p class="muted pempty">The pane could not be shown.</p></aside>}><SidePane /></ErrorBoundary>
          <ErrorBoundary fallback={(e, reset) => <div class="crash"><h3>The sheet could not be shown</h3><p>{String(e).slice(0, 300)}</p><p>Your work is safe: save it (Ctrl+S), then try again. Please report this on GitHub (Help › Report an Issue).</p><button class="btn pri" onClick={reset}>Try again</button></div>}><SheetView /></ErrorBoundary>
        </Show></div>
      </main>
      <Status />
      <Show when={backstage()}><Backstage /></Show>
      <For each={dialogs()}>{d => d()}</For>
      <Menu /><Toast />
    </div>
  );
};

render(() => <App />, document.getElementById("app")!);
