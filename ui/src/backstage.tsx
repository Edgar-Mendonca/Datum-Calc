// File (backstage): home with new sheets and recent files, export, print, options, updates, roadmap.
import { For, Show, createSignal, createResource, onMount, JSX } from "solid-js";
import { PrintPage, PAPERS } from "./print";
import { RoadmapPage } from "./roadmap";
import { Options, Out, PackCard } from "./api";
import { backstage, setBackstage, call, serial, out, setOut, opts, setOpts, toast, setThemeRaw, applyTheme, applyTextSize } from "./store";
import { C, keep } from "./cmds";
import * as D from "./dialogs";
import { exportHtml, exportDocx } from "./export";
import { Icon, Text, Pick, Check } from "./ui";
import { listen, invoke } from "./api";

type Info = { current: string; latest: string | null; beta: boolean; available: boolean; notes: string; published: string; url: string | null; sums: string | null; size: number; page: string };
export const [update, setUpdate] = createSignal<Info | null>(null);
export const [checking, setChecking] = createSignal(false), [checkedAt, setCheckedAt] = createSignal("");
export const checkUpdate = async (quiet: boolean) => {
  setChecking(true);
  try { setUpdate(await invoke<Info>("check_update")); setCheckedAt(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })); if (!quiet) toast(update()?.available ? `Version ${update()!.latest} is available.` : "You have the latest version.", true); }
  catch (e) { if (!quiet) toast(`Could not check for updates: ${e}`); }
  finally { setChecking(false); }
};
/** Links to the project on GitHub: code, releases (change log) and issues (report a problem). */
export const GitHubLinks = () => (
  <div class="ghlinks">
    <For each={[["", "GitHub", "The project and its code"], ["/releases", "Releases", "Every version and its change log"], ["/issues/new", "Report an issue", "Tell us about a bug or an idea"]]}>{([path, l, t]) =>
      <button class="btn" title={t} onClick={() => C.github(path)}><svg class="ic"><use href={path === "/issues/new" ? "#i-bug" : path ? "#i-tag" : "#i-github"} /></svg>{l}</button>}</For>
  </div>
);

/** Release notes: headings, bullets and bold, enough for the changelog. */
const md = (s: string) => s.split("\n").map(l => {
  const e = l.replace(/[&<>]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]!).replace(/\*\*(.+?)\*\*/g, "<b>$1</b>").replace(/`(.+?)`/g, "<code>$1</code>");
  return l.startsWith("## ") ? `<h3>${e.slice(3)}</h3>` : l.startsWith("- ") ? `<li>${e.slice(2)}</li>` : e.trim() ? `<p>${e}</p>` : "";
}).join("");

/** File › New: a blank sheet or one of the calc packs, grouped by field. */
const NewPage = () => {
  const [packs] = createResource(() => call<PackCard[]>("packs"));
  const [tpls, { refetch }] = createResource(() => call<{ id: string; name: string; regions: number }[]>("templates"));
  const fields = () => [...new Set((packs() ?? []).map(p => p.field))];
  return (
    <div><h1>New</h1>
      <div class="tiles"><button class="tile" onClick={C.newSheet}><div class="pic"><svg class="ic"><use href="#i-new" /></svg></div><b>Blank Sheet</b><span>An empty calc sheet with your title block.</span></button></div>
      <h2>Your templates</h2>
      <p class="muted">Sheets of your own to start from. Save the open sheet as one with Save as template.</p>
      <div class="tiles tpls">
        <button class="tile" onClick={() => D.saveTemplate(() => refetch())}><div class="pic"><svg class="ic"><use href="#i-saveas" /></svg></div><b>Save as template…</b><span>The open sheet, to start new ones from.</span></button>
        <For each={tpls() ?? []}>{t => <div class="tile tpl"><button class="tplopen" onClick={() => C.template(t.id)}><div class="pic"><svg class="ic"><use href="#i-template" /></svg><small>{t.regions} regions</small></div><b>{t.name}</b></button>
          <button class="btn sm tpldel" title={`Delete the template “${t.name}”`} onClick={() => D.confirm(`Delete the template “${t.name}”? Sheets made from it are not affected.`, "Delete", async () => { await call("delete_template", { id: t.id }); refetch(); })}>Delete</button></div>}</For>
      </div>
      <h2>Calc packs</h2>
      <p class="muted">Ready sheets with the inputs at the top (highlighted), the results and checks below and the references at the end. Change the inputs to your case. Each pack is checked against a hand calculation in Datum Calc's tests.</p>
      <For each={fields()}>{f => <><h3 class="packf">{f}</h3><div class="tiles packs">
        <For each={(packs() ?? []).filter(p => p.field === f)}>{p => <button class="tile" title={p.scope || p.desc} onClick={() => C.pack(p.id)}><div class="pic"><Mini seed={p.id} regions={p.regions} checks={p.checks} /><small>{p.checks} check{p.checks > 1 ? "s" : ""}</small></div><b>{p.name}</b><span>{p.desc}</span><Show when={p.preliminary}><em class="prelim" title="A simplified calculation: it does not show compliance with a code or a vendor's guarantee">Preliminary</em></Show></button>}</For>
      </div></>}</For>
    </div>
  );
};

/** A small picture of a calc sheet: highlighted inputs at the top, maths, then a green tick per check. */
export const Mini = (p: { seed: string; regions: number; checks: number }) => {
  const h = (i: number) => ([...p.seed].reduce((x, c) => (x * 31 + c.charCodeAt(0) + i) >>> 0, 7) % 40) + 30;
  const n = Math.min(9, Math.max(4, p.regions)), c = Math.min(3, p.checks);
  return (
    <svg viewBox="0 0 100 60" aria-hidden="true">
      <rect x="22" y="3" width="56" height="54" fill="var(--bg2)" stroke="var(--line)" />
      <rect x="25" y="6" width="50" height="9" fill="var(--ic-y)" />
      <For each={[...Array(n).keys()]}>{i => <rect x="27" y={8 + i * 5} width={i < 2 ? h(i) * 0.45 : h(i) * 0.6} height="1.6" fill={i < 2 ? "#A8650F" : "var(--muted)"} opacity={i < 2 ? 1 : 0.55} />}</For>
      <For each={[...Array(c).keys()]}>{i => <path d={`M66 ${18 + i * 10}l2.5 2.5l5 -5`} fill="none" stroke="#1E7D46" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />}</For>
    </svg>
  );
};
const Section = (p: { t: string; extra?: JSX.Element; children: JSX.Element }) => <section class="hsec"><div class="hhead"><h2>{p.t}</h2>{p.extra}</div>{p.children}</section>;
const importTable = async () => { if (!out()) await C.newSheet(); if (!out()) return; setBackstage(null); C.importTable(); };

const Home = () => {
  const [packs] = createResource(() => call<PackCard[]>("packs"));
  const [recent] = createResource(() => call<{ path: string; name: string; modified: string }[]>("recent"));
  const [field, setField] = createSignal("All"), [q, setQ] = createSignal("");
  const fields = () => ["All", ...new Set((packs() ?? []).map(p => p.field))];
  const shown = () => (packs() ?? []).filter(p => (field() === "All" || p.field === field()) && (!q() || `${p.name} ${p.desc} ${p.field}`.toLowerCase().includes(q().toLowerCase())));
  return (
    <div class="home">
      <div>
        <h1>Good {new Date().getHours() < 12 ? "morning" : new Date().getHours() < 18 ? "afternoon" : "evening"}</h1>
        <Section t="New">
          <div class="tiles big">
            <button class="tile" onClick={C.newSheet}><div class="pic"><svg class="ic"><use href="#i-new" /></svg></div><b>Blank Sheet</b><span>An empty calc sheet with your title block.</span></button>
            <button class="tile" onClick={() => C.open()}><div class="pic"><svg class="ic"><use href="#i-open" /></svg><small>.dcalc</small></div><b>Open</b><span>A Datum Calc sheet on this computer.</span></button>
            <button class="tile" onClick={importTable}><div class="pic"><svg class="ic"><use href="#i-import" /></svg><small>.xlsx · .csv</small></div><b>Import a table</b><span>A table from a workbook (.xlsx), a CSV or a text file, its columns named and with units.</span></button>
            <button class="tile" onClick={() => C.pack("getting-started")}><div class="pic"><svg class="ic"><use href="#i-start" /></svg></div><b>Getting Started</b><span>A short sheet that shows how Datum Calc works, by example.</span></button>
          </div>
        </Section>
        <Section t="Recent">
          <Show when={(recent() ?? []).length} fallback={<p class="muted">Sheets you open or save appear here.</p>}>
            <div class="rcards"><For each={(recent() ?? []).slice(0, 8)}>{r => <button class="rcard" title={r.path} onClick={() => C.open(r.path)}>
              <div class="pic"><svg class="ic"><use href="#i-sheet" /></svg></div><b>{r.name}</b><span class="muted">{r.path}</span><small class="muted">Saved {r.modified}</small>
            </button>}</For></div>
          </Show>
        </Section>
        <Section t={`Calc packs · ${packs()?.length ?? ""}`} extra={<><div class="chips" role="group" aria-label="Field"><For each={fields()}>{f => <button classList={{ on: field() === f }} aria-pressed={field() === f} onClick={() => setField(f)}>{f}</button>}</For></div>
          <input class="psearch" type="search" placeholder="Find a pack" aria-label="Find a pack" value={q()} onInput={e => setQ(e.currentTarget.value)} /></>}>
          <div class="tiles">
            <For each={shown()} fallback={<p class="muted">No pack matches.</p>}>{p => <button class="tile" title={p.scope || p.desc} onClick={() => C.pack(p.id)}><div class="pic"><Mini seed={p.id} regions={p.regions} checks={p.checks} /></div><b>{p.name}</b><span>{p.desc}</span><em>{p.field} · {p.checks} check{p.checks === 1 ? "" : "s"}</em><Show when={p.preliminary}><em class="prelim" title="A simplified calculation: it does not show compliance with a code or a vendor's guarantee">Preliminary</em></Show></button>}</For>
          </div>
        </Section>
        <Section t="Learn and plan">
          <div class="tiles big">
            <button class="tile" onClick={() => setBackstage("new")}><div class="pic"><svg class="ic"><use href="#i-template" /></svg></div><b>Your templates</b><span>Sheets of your own to start from, and every pack by field.</span></button>
            <button class="tile" onClick={() => setBackstage("roadmap")}><div class="pic"><svg class="ic"><use href="#i-roadmap" /></svg></div><b>Roadmap</b><span>Everything Datum Calc will do, and when.</span></button>
          </div>
        </Section>
      </div>
      <UpdateCard />
    </div>
  );
};

const UpdateCard = () => {
  const [pct, setPct] = createSignal<number | null>(null);
  const [ver] = createResource(() => call<string>("version"));
  onMount(() => { listen("update-progress", (p: number) => setPct(p)); if (!update()) checkUpdate(true); });
  const install = () => keep(async discarded => { const u = update(); if (!u?.url) return; setPct(0); await call("install_update", { url: u.url, sums: u.sums, discard: !!discarded }); setPct(null); });
  return (
    <div class="card">
      <div class="brand"><img src="logo.svg" alt="" /><div><b>Datum Calc</b><span class="muted">Version {ver()}{opts().beta ? " · beta channel" : ""}</span></div></div>
      <Show when={update()} fallback={<><span class="pill">{checking() ? "Checking for updates…" : "Not checked yet"}</span><button class="btn wide" disabled={checking()} onClick={() => checkUpdate(false)}>{checking() ? <><i class="spin" /> Checking…</> : "Check for updates"}</button><GitHubLinks /></>}>{u => <>
        <Show when={u().available} fallback={<span class="pill ok">You have the latest version</span>}><span class="pill warn">Version {u().latest}{u().beta ? " (beta)" : ""} is ready</span></Show>
        <Show when={u().available && u().url}><button class="btn pri wide" disabled={pct() !== null} onClick={install}>{pct() === null ? `Update now (${Math.max(1, Math.round(u().size / 1048576))} MB)` : `Downloading… ${pct()}%`}</button></Show>
        <Show when={pct() !== null}><div class="prog"><i style={{ width: `${pct()}%` }} /></div></Show>
        <button class="btn wide" disabled={checking()} onClick={() => checkUpdate(false)}>{checking() ? <><i class="spin" /> Checking…</> : "Check again"}</button>
        <Show when={checkedAt() && !checking()}><span class="muted small">Checked at {checkedAt()}</span></Show>
        <GitHubLinks />
        <div class="notes"><h3>What's new{u().latest ? ` in ${u().latest}` : ""}</h3><div innerHTML={md(u().notes || "Release notes will appear here.")} /></div>
      </>}</Show>
    </div>
  );
};

/** The sheet as plain text, one region per line (for pasting into a report or an e-mail). */
const asText = () => out()!.sheet.regions.filter(r => !r.hide).map(r => r.text).join("\n");
const Export = () => (
  <div><h1>Export</h1>
    <div class="tiles">
      <button class="tile" onClick={() => setBackstage("print")}><div class="pic"><svg class="ic"><use href="#i-pdf" /></svg></div><b>PDF</b><span>Print the calc sheet and choose “Save as PDF” as the printer.</span></button>
      <button class="tile" onClick={() => exportDocx()}><div class="pic"><svg class="ic"><use href="#i-text" /></svg><small>.docx</small></div><b>Document</b><span>The calc sheet as a .docx document for word processors: equations you can edit, results, checks, tables, plots and pictures.</span></button>
      <button class="tile" onClick={() => exportHtml()}><div class="pic"><svg class="ic"><use href="#i-export" /></svg><small>.html</small></div><b>Web page</b><span>One self-contained page that any browser shows, maths included, to share or put on an intranet.</span></button>
      <button class="tile" onClick={() => C.csv()}><div class="pic"><svg class="ic"><use href="#i-table" /></svg><small>.csv</small></div><b>Inputs and results (CSV)</b><span>Every named value with its unit, and every check: opens in any spreadsheet.</span></button>
      <button class="tile" onClick={async () => { await navigator.clipboard?.writeText(asText()).catch(() => {}); toast("The sheet was copied as text.", true); }}><div class="pic"><svg class="ic"><use href="#i-copy" /></svg></div><b>Copy as text</b><span>Every region as a line of text, to paste anywhere.</span></button>
      <button class="tile" onClick={async () => { const p = await call<string | null>("save_file", { name: `${out()!.sheet.name}.txt`, data: asText() }); if (p) toast(`Saved ${p}`, true); }}><div class="pic"><svg class="ic"><use href="#i-export" /></svg><small>.txt</small></div><b>Text file</b><span>The same text, saved as a file.</span></button>
    </div>
  </div>
);

/** One option: name and a one-line explanation on the left, the control on the right. */
const Opt = (p: { l: string; hint?: string; children: JSX.Element }) => <div class="opt"><div><b>{p.l}</b>{p.hint && <small>{p.hint}</small>}</div><div class="ctl" ref={el => queueMicrotask(() => el.querySelectorAll("input, select, textarea").forEach(c => c.getAttribute("aria-label") || c.closest("label") || c.setAttribute("aria-label", p.l)))}>{p.children}</div></div>;
const Sec = (p: { t: string; about: string; children: JSX.Element }) => <section class="osec"><h2>{p.t}</h2><p class="muted">{p.about}</p>{p.children}</section>;

const OptionsPage = () => {
  const [o, setO] = createSignal<Options>({ ...opts() });
  const save = async () => { const r = await serial(() => call<Out>("set_options", { opts: o() })); if (r) { setOpts(o()); setOut(r); toast("Options saved.", true); } };
  const put = <K extends keyof Options>(k: K, v: Options[K]) => setO({ ...o(), [k]: v });
  return (
    <div class="options"><h1>Options</h1>
      <p class="muted">Settings for Datum Calc on this computer. Defaults for new sheets apply when a sheet is created; change an open sheet from Home › Sheet.</p>
      <Sec t="General" about="How the window and numbers look.">
        <Opt l="Theme" hint="Auto follows the Windows light or dark setting. Printed sheets are always black on white."><Pick value={o().theme || "auto"} set={v => { put("theme", v); setThemeRaw(v); applyTheme(); }} options={[["auto", "Auto (follow Windows)"], ["light", "Light"], ["dark", "Dark"]]} /></Opt>
        <Opt l="Text size" hint="Makes the whole window larger: the ribbon, the panes and the sheet. Printed sheets keep their size."><Pick value={String(o().textSize || 100)} set={v => { put("textSize", +v); applyTextSize(+v); }} options={[["100", "100 % (normal)"], ["112", "112 %"], ["125", "125 %"], ["150", "150 %"]]} /></Opt>
        <Opt l="Number format" hint="How results are written. Engineering notation uses powers of ten in steps of three (12.5×10³)."><Pick value={o().number || "auto"} set={v => put("number", v)} options={[["auto", "Plain, engineering for very large or small numbers"], ["eng", "Always engineering notation"]]} /></Opt>
      </Sec>
      <Sec t="Start-up and saving" about="What happens when Datum Calc starts, and how your work is protected.">
        <Opt l="When Datum Calc starts" hint="Open the File page, or reopen the sheet you used last."><Pick value={o().openLast ? "last" : "home"} set={v => put("openLast", v === "last")} options={[["home", "Show the File page"], ["last", "Reopen the last sheet"]]} /></Opt>
        <Opt l="Recovery copy every" hint="A copy is kept while you work, so a crash or power cut loses little. 0 turns it off."><span class="inline"><input type="number" min="0" style={{ width: "70px" }} value={o().autosave} onChange={e => put("autosave", +e.currentTarget.value)} /> minutes</span></Opt>
      </Sec>
      <Sec t="New sheets" about="Defaults given to every new sheet. Each sheet keeps its own settings afterwards.">
        <Opt l="Unit system" hint="The units results are shown in when you have not chosen one."><Pick value={o().units} set={v => put("units", v)} options={[["SI", "SI (m, kg, s, N, Pa, W)"], ["US", "US customary (ft, lb, psi, hp, °F)"]]} /></Opt>
        <Opt l="Significant figures" hint="How many figures results show (2 to 10)."><input type="number" min="2" max="10" style={{ width: "70px" }} value={o().digits} onChange={e => put("digits", Math.min(10, Math.max(2, +e.currentTarget.value)))} /></Opt>
        <Opt l="Paper" hint="Paper for printing new sheets."><Pick value={o().paper || "A4"} set={v => put("paper", v)} options={PAPERS.map(p => p[0])} /></Opt>
      </Sec>
      <Sec t="Title block" about="Filled in on every new sheet. Change a sheet's own title block from Home › Title Block.">
        <Opt l="Company" hint="Printed in the title block."><Text value={o().company} set={v => put("company", v)} /></Opt>
        <Opt l="Prepared by" hint="Your name or initials."><Text value={o().by} set={v => put("by", v)} /></Opt>
        <Opt l="Checked by" hint="Left empty unless the same person checks every sheet."><Text value={o().checked} set={v => put("checked", v)} /></Opt>
        <Opt l="Client" hint="Left empty unless every sheet is for the same client."><Text value={o().client} set={v => put("client", v)} /></Opt>
        <Opt l="Company logo" hint="PNG or JPG, printed at the top left of each page."><span class="inline">{o().logo && <img src={o().logo} class="logoprev" />}<button class="btn sm" onClick={async () => { const l = await call<string | null>("pick_image"); if (l) put("logo", l); }}>Choose picture…</button>{o().logo && <button class="btn sm" onClick={() => put("logo", "")}>Remove</button>}</span></Opt>
      </Sec>
      <Sec t="Updates" about="Datum Calc checks GitHub for new versions when it starts. Updates install from File › Updates.">
        <Opt l="Beta versions" hint="Get new features early. They may have bugs."><Check label="Get beta versions" value={o().beta} set={v => put("beta", v)} /></Opt>
      </Sec>
      <p class="osave"><button class="btn pri" onClick={save}>Save options</button><span class="muted">Datum Calc keeps everything on this computer. Its only connection is the update check to GitHub.</span></p>
    </div>
  );
};

export const Backstage = () => (
  <section class="bs" aria-label="File">
    <aside aria-label="File pages">
      <button class="back" onClick={() => out() && setBackstage(null)} title="Back to the sheet (Esc)" aria-label="Back to the sheet">←</button>
      <For each={[["home", "home", "Home"], ["new", "new", "New"], ["open", "open", "Open"], ["import", "import", "Import"], ["save", "save", "Save"], ["saveas", "saveas", "Save As"], ["export", "export", "Export"], ["print", "print", "Print"], ["roadmap", "roadmap", "Roadmap"]]}>{([k, i, l]) =>
        <button classList={{ on: backstage() === k }} onClick={() => {
          if (k === "open") C.open(); else if (k === "import") importTable(); else if (k === "save") C.save(); else if (k === "saveas") C.save(true);
          else setBackstage(k);
        }}><Icon n={i} size={22} />{l}</button>}</For>
      <span class="grow" />
      <button classList={{ on: backstage() === "options" }} onClick={() => setBackstage("options")}><Icon n="opts" size={22} />Options</button>
      <button classList={{ on: backstage() === "about" }} onClick={() => setBackstage("about")}><Icon n="upd" size={22} />Updates</button>
    </aside>
    <section class="bsmain">
      <Show when={backstage() === "home"}><Home /></Show>
      <Show when={backstage() === "new"}><NewPage /></Show>
      <Show when={backstage() === "export"}><Export /></Show>
      <Show when={backstage() === "options"}><OptionsPage /></Show>
      <Show when={backstage() === "print"}><PrintPage /></Show>
      <Show when={backstage() === "roadmap"}><RoadmapPage /></Show>
      <Show when={backstage() === "about"}><div class="about"><h1>Updates</h1><UpdateCard /><p><button class="btn" onClick={() => D.shortcuts()}>Keyboard shortcuts</button></p></div></Show>
    </section>
  </section>
);
