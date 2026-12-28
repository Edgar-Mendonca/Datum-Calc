// What the engine worked out, shown: maths (KaTeX), results with their units, PASS/FAIL badges,
// errors on their line, plots, and the Variables panel. Used on screen and on paper.
import { For, Show, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import katex from "katex";
import "katex/dist/katex.min.css";
import { Chart, type ChartConfiguration, LineController, LineElement, PointElement, LinearScale, LogarithmicScale, Tooltip, Legend } from "chart.js";
import { ContourOut, MatOut, PlotOut, Region, RegionOut, SliderOut, TableOut } from "./api";
import { out, act, call, openMenu, openDialog, toast, preview } from "./store";
import { Dialog, Icon } from "./ui";

Chart.register(LineController, LineElement, PointElement, LinearScale, LogarithmicScale, Tooltip, Legend);

const cache = new Map<string, string>();
/** LaTeX to HTML, cached (the same maths is drawn again on every change). */
export const tex = (s: string) => {
  let h = cache.get(s);
  if (h === undefined) {
    try { h = katex.renderToString(s, { throwOnError: false, output: "htmlAndMathml", strict: false }); } catch { h = s; }
    if (cache.size > 4000) cache.clear();
    cache.set(s, h);
  }
  return h;
};
export const Tex = (p: { s: string; class?: string; display?: boolean }) => <span class={`tex ${p.class ?? ""}`} innerHTML={tex(p.display ? `\\displaystyle ${p.s}` : p.s)} />;

/** The engine's output for each region, by id. */
export const outs = createMemo(() => new Map((out()?.calc.regions ?? []).map(r => [r.id, r] as [number, RegionOut])));

const unitMenu = (e: MouseEvent, r: Region, o: RegionOut) => openMenu(e, [
  { label: "Automatic", on: !r.unit, run: () => act({ Set: { id: r.id, field: "unit", value: "" } }) }, "-",
  // Standard gravity is the unit gn, read and shown as g (g typed after a number is the gram).
  ...o.units.map(u => ({ label: u === "gn" ? "g (standard gravity)" : u, on: r.unit === u, run: () => act({ Set: { id: r.id, field: "unit", value: u } }) })), "-",
  { label: "Other unit…", on: !!r.unit && !o.units.includes(r.unit), run: () => otherUnit(r, o) },
]);

/** Any unit of the same kind, typed: kN·mm, lbf·in, J/rad, W/(m²·K). The engine says if it does not fit. */
const otherUnit = (r: Region, o: RegionOut) => openDialog(() => {
  const [u, setU] = createSignal(r.unit || o.unit);
  return (
    <Dialog title="Show this result in" ok={() => { act({ Set: { id: r.id, field: "unit", value: u().trim() } }); }} help="units">
      <p class="muted">Type any unit of the same kind, such as N*m, kN*mm, lbf*in, W/(m^2*K) or rad/s.</p>
      <input class="find" value={u()} onInput={e => setU(e.currentTarget.value)} />
    </Dialog>
  );
});

/** A slider on an input line (0.2.29): dragging works the sheet out with each value (nothing is changed until it is
 *  let go, which is one step to undo); the engine snaps the value to the step and writes it on the line. One value is
 *  worked out at a time, the latest. */
const SliderView = (p: { r: Region; s: SliderOut }) => {
  let next: number | null = null, going = false;
  const send = async () => {
    if (going || next === null) return;
    going = true; const v = next; next = null;
    await preview({ Slide: { id: p.r.id, value: v } });
    going = false; send();
  };
  const name = () => p.r.text.split("=")[0].trim();
  const num = (v: number) => (+v.toPrecision(6)).toString().replace("-", "−");
  return (
    <div class="slider" onMouseDown={e => e.stopPropagation()} onDblClick={e => e.stopPropagation()}>
      <span class="sl muted">{num(p.s.lo)}</span>
      <input type="range" disabled={!!p.r.lock} title={p.r.lock ? "Locked: unlock the line to move its slider" : undefined} min={p.s.lo} max={p.s.hi} step={p.s.step} value={p.s.value} aria-label={`${name()}${p.s.unit ? ` in ${p.s.unit}` : ""}`} aria-valuetext={`${num(p.s.value)} ${p.s.unit}`.trim()}
        onInput={e => { next = +e.currentTarget.value; send(); }}
        onChange={e => { next = null; act({ Slide: { id: p.r.id, value: +e.currentTarget.value } }); }} />
      <span class="sl muted">{num(p.s.hi)}{p.s.unit ? ` ${p.s.unit}` : ""}</span>
      <button class="sbtn" title="The slider's range and step" onClick={() => sliderRange(p.r, p.s)}><Icon n="ruler" /></button>
    </div>
  );
};

/** The slider's least and greatest values and its step, in the unit typed on the line. */
export const sliderRange = (r: Region, s: SliderOut) => openDialog(() => {
  const [v, setV] = createSignal({ lo: String(s.lo), hi: String(s.hi), step: String(s.step) });
  const f = (k: "lo" | "hi" | "step", l: string) => <><label>{l}{s.unit ? ` (${s.unit})` : ""}</label><input value={v()[k]} inputmode="decimal" onInput={e => setV({ ...v(), [k]: e.currentTarget.value })} /></>;
  return (
    <Dialog title="Slider" help="slider" ok={() => act({ Set: { id: r.id, field: "data", value: { ...(r.data ?? {}), slider: { lo: +v().lo, hi: +v().hi, step: +v().step } } } })}
      extra={<button class="btn" onClick={() => { act({ Slider: { id: r.id, on: false } }); }}>Take Away</button>}>
      <p class="muted">The range the slider moves over and its step, in the unit typed on the line.</p>
      <div class="form">{f("lo", "Least")}{f("hi", "Greatest")}{f("step", "Step")}</div>
    </Dialog>
  );
});

/** The text the user typed, with the part in error underlined. */
const Marked = (p: { text: string; from: number; to: number }) => {
  const c = () => [...p.text];
  return <code class="marked">{c().slice(0, p.from).join("")}<mark>{c().slice(p.from, Math.max(p.to, p.from + 1)).join("") || " "}</mark>{c().slice(Math.max(p.to, p.from + 1)).join("")}</code>;
};

/** A utilisation as 0.82; anything that is not a finite number shows nothing. */
export const ratio = (x: unknown, n = 2) => typeof x === "number" && Number.isFinite(x) ? x.toFixed(n) : "";

export const Badge = (p: { pass: boolean }) => <span class="badge" classList={{ pass: p.pass, fail: !p.pass }}>{p.pass ? "✓ PASS" : "✗ FAIL"}</span>;

/** A math, check, solve or plot region as maths with its result. `paper` drops the screen-only parts. */
export const MathView = (p: { r: Region; paper?: boolean }) => {
  // A memo: an unchanged result (the same object, see setOut) redraws nothing.
  const o = createMemo(() => outs().get(p.r.id));
  return (
    <Show when={o()} fallback={<div class="rtxt">{p.r.text}</div>}>{o => <>
      <Show when={p.r.text.trim() && p.r.kind === "table"}><div class="tcap">{p.r.text}</div></Show>
      <div class="mline" classList={{ none: p.r.kind === "table" || p.r.kind === "material" }}>
        <Show when={o().latex}><Tex s={o().latex} display /></Show>
        <Show when={o().subst_tex && !o().check}><Tex s={`= ${o().subst_tex}`} class="subst" display /></Show>
        <Show when={o().result_tex && !o().input && !o().check}><Tex s={o().result_tex.startsWith("\\Rightarrow") ? o().result_tex : `= ${o().result_tex}`} class="res" display /></Show>
        <Show when={!p.paper && o().units.length && !o().check}>
          <button class="unitbtn" title="Show the result in another unit" onMouseDown={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); unitMenu(e, p.r, o()); }}>{p.r.unit ? "unit ▾" : "▾"}</button>
        </Show>
        <Show when={o().check}>{c => <span class="checkout"><Badge pass={c().pass} /><Show when={ratio(c().ratio)}><span class="ratio">utilisation <b>{ratio(c().ratio)}</b></span></Show></span>}</Show>
        <Show when={o().note}><span class="note">{o().note}</span></Show>
      </div>
      <Show when={!p.paper && o().slider}>{s => <SliderView r={p.r} s={s()} />}</Show>
      <Show when={o().status}><div class="rstat">{o().status}</div></Show>
      <Show when={o().check}>{c => <div class="checkvals">{c().lhs} {({ "<=": "≤", ">=": "≥", "!=": "≠", "==": "=" } as Record<string, string>)[c().op] ?? c().op} {c().rhs}</div>}</Show>
      {/* Keyed: a recalculation that changes a plot's data (a new object; unchanged ones keep theirs) draws it again. */}
      <Show when={o().plot} keyed>{pl => <PlotView p={pl} id={p.r.id} paper={p.paper} />}</Show>
      <Show when={o().contour} keyed>{c => <ContourView c={c} paper={p.paper} />}</Show>
      <Show when={o().table}>{t => <><TableView t={t()} /><Show when={t().source}><div class="tsrc muted">{t().source}</div></Show><Show when={!p.paper && t().rows > 0}><TableExport id={p.r.id} /></Show></>}</Show>
      <Show when={o().material}>{m => <MaterialView m={m()} />}</Show>
      <Show when={o().error}>{e => <div class="rerr" role="alert"><span class="ico">⚠</span><span>{e().msg}</span><Show when={!p.paper && e().to > e().from}><Marked text={p.r.text} from={e().from} to={e().to} /></Show></div>}</Show>
      <Show when={o().warn}><div class="rwarn"><span class="ico">⚠</span>{o().warn}</div></Show>
    </>}</Show>
  );
};

const COLORS = ["#0072B2", "#E69F00", "#009E73", "#D55E00", "#CC79A7", "#56B4E9", "#F0E442", "#000000"];
/** A plot in the family chart style: white plot area, thin axes, Okabe-Ito colours, crosshair tooltip, PNG button. */
/** Plots are drawn together in the next frame, once the page is built: each chart reads its box's style, and
 *  doing that while the page is still being built made the browser restyle the whole page once per plot. */
const queue: (() => void)[] = [];
const later = (f: () => void) => { if (!queue.length) requestAnimationFrame(() => { for (const g of queue.splice(0)) try { g(); } catch (e) { console.error(e); } }); queue.push(f); };
export const PlotView = (p: { p: PlotOut; id: number; paper?: boolean }) => {
  let cv!: HTMLCanvasElement;
  let chart: Chart<"line"> | undefined;
  let gone = false;
  onMount(() => {
    // The settings are made now (bad data fails here, inside the region's error boundary); the chart in the batch.
    const cfg: ChartConfiguration<"line"> = {
      type: "line",
      // Measured points (points(xs, ys)) are markers with their own x values; curves are lines.
      data: { datasets: p.p.series.map((s, k) => s.points
        ? { label: s.label, data: (s.xs ?? []).map((x, i) => ({ x, y: Number.isFinite(s.ys[i]) ? s.ys[i] : null })) as any, borderColor: COLORS[k % 8], backgroundColor: "#FFFFFF", borderWidth: 1.6, pointRadius: 3.5, pointHoverRadius: 5, showLine: false }
        : { label: s.label, data: p.p.xs.map((x, i) => ({ x, y: Number.isFinite(s.ys[i]) ? s.ys[i] : null })) as any, borderColor: COLORS[k % 8], backgroundColor: COLORS[k % 8], borderWidth: 1.8, pointRadius: 0, spanGaps: false }) },
      options: {
        animation: false, responsive: true, maintainAspectRatio: false, parsing: false, normalized: true,
        interaction: p.p.series.some(s => s.points) ? { mode: "nearest", intersect: false, axis: "x" } : { mode: "index", intersect: false },
        plugins: { legend: { display: p.p.series.length > 1, position: "top", labels: { boxWidth: 14, font: { family: "IBM Plex Sans", size: 11 }, color: "#1B2733" } },
          tooltip: { enabled: !p.paper, callbacks: { title: it => `${p.p.xlabel} = ${(it[0]?.parsed.x ?? 0).toPrecision(4)} ${p.p.xunit}`, label: it => `${it.dataset.label}: ${(it.parsed.y ?? 0).toPrecision(4)} ${p.p.yunit}` } } },
        scales: {
          // A log axis labels its decades only (10, 100, 1000 …); the grid still shows the steps between.
          // The ends are rounded to 12 figures, so a unit conversion's round-off (12 960.000000000002) does not show in their labels.
          x: { type: p.p.logx ? "logarithmic" : "linear", min: +p.p.xs[0].toPrecision(12), max: +p.p.xs[p.p.xs.length - 1].toPrecision(12), title: { display: true, text: `${p.p.xlabel}${p.p.xunit ? ` (${p.p.xunit})` : ""}`, color: "#1B2733", font: { family: "IBM Plex Sans", size: 11 } }, grid: { color: "#EEF0F2" }, border: { color: "#5B6878" },
            ticks: { color: "#3B4859", font: { size: 10 }, ...(p.p.logx ? { autoSkip: false, maxRotation: 0, callback: (v: string | number) => Math.abs(Math.log10(+v) - Math.round(Math.log10(+v))) < 1e-9 ? (+v).toLocaleString("en-US").replace(/,/g, "\u2009") : "" } : {}) } },
          y: { title: { display: !!p.p.yunit, text: p.p.yunit, color: "#1B2733", font: { family: "IBM Plex Sans", size: 11 } }, grid: { color: "#EEF0F2" }, border: { color: "#5B6878" }, ticks: { color: "#3B4859", font: { size: 10 } } },
        },
      },
      plugins: [{ id: "cross", afterDraw: c => { const a = (c.tooltip as any)?._active?.[0]; if (!a || p.paper) return; const { ctx, chartArea: { top, bottom } } = c; ctx.save(); ctx.strokeStyle = "#8D99A8"; ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.moveTo(a.element.x, top); ctx.lineTo(a.element.x, bottom); ctx.stroke(); ctx.restore(); } }],
    };
    later(() => { if (!gone) chart = new Chart(cv, cfg); });
  });
  onCleanup(() => { gone = true; chart?.destroy(); });
  const png = async () => { const d = cv.toDataURL("image/png"); const path = await call<string | null>("save_file", { name: "plot.png", data: d }); if (path) toast(`Saved ${path}`, true); };
  return (
    <div class="plotbox" classList={{ paper: p.paper }}>
      <Show when={!p.paper}><button class="btn sm pngbtn" onMouseDown={e => e.stopPropagation()} onClick={png} title="Save the plot as a PNG picture"><Icon n="image" />PNG</button></Show>
      <canvas ref={cv} />
    </div>
  );
};

/** A contour plot (0.2.28): the engine's grid coloured from light (least) to dark (greatest) blue, its lines at the
 *  round levels it chose, a colour bar with those levels, and the value under the pointer. Everything drawn is the
 *  engine's: the window only places it. */
const RAMP = ["#F7FBFF", "#DEEBF7", "#C6DBEF", "#9ECAE1", "#6BAED6", "#3182BD", "#08519C"].map(h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)));
const ramp = (t: number) => { const u = Math.min(1, Math.max(0, t)) * (RAMP.length - 1), i = Math.min(RAMP.length - 2, Math.floor(u)), f = u - i; return RAMP[i].map((a, k) => Math.round(a + (RAMP[i + 1][k] - a) * f)); };
/** Round tick values for an axis (1, 2 or 5 times a power of ten), at most about n of them. */
const ticks = (a: number, b: number, n: number) => {
  const lo = Math.min(a, b), hi = Math.max(a, b), raw = (hi - lo) / n, p = 10 ** Math.floor(Math.log10(raw || 1));
  const step = [1, 2, 5, 10].map(m => m * p).find(s => s >= raw) ?? 10 * p, out: number[] = [];
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9; k++) out.push(+(k * step).toPrecision(12));
  return out;
};
const num = (v: number) => (Math.abs(v) >= 1e5 || (Math.abs(v) < 1e-3 && v !== 0) ? v.toExponential(2) : (+v.toPrecision(4)).toString()).replace("-", "−");
export const ContourView = (p: { c: ContourOut; paper?: boolean }) => {
  let box!: HTMLDivElement, cv!: HTMLCanvasElement;
  const [tip, setTip] = createSignal<{ x: number; y: number; t: string } | null>(null);
  const c = p.c, nx = c.xs.length, ny = c.ys.length;
  const fin = c.z.filter(v => Number.isFinite(v)), zlo = Math.min(...fin), zhi = Math.max(...fin);
  const M = { l: 54, r: 78, t: p.paper ? 10 : 30, b: 38 }; // room above for the PNG button on the screen
  const area = () => ({ w: Math.max(40, box.clientWidth - M.l - M.r), h: Math.max(40, box.clientHeight - M.t - M.b) });
  const draw = () => {
    const dpr = window.devicePixelRatio || 1, W = box.clientWidth, H = box.clientHeight;
    if (!W || !H) return;
    cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); cv.style.width = `${W}px`; cv.style.height = `${H}px`;
    const g = cv.getContext("2d")!, { w, h } = area();
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.fillStyle = "#fff"; g.fillRect(0, 0, W, H);
    const [x0, x1, y0, y1] = [c.xs[0], c.xs[nx - 1], c.ys[0], c.ys[ny - 1]];
    const X = (x: number) => M.l + (x - x0) / (x1 - x0) * w, Y = (y: number) => M.t + h - (y - y0) / (y1 - y0) * h;
    // The grid as a small picture, one pixel per point, scaled up smoothly; half a cell beyond each edge is clipped.
    const img = document.createElement("canvas"); img.width = nx; img.height = ny;
    const ig = img.getContext("2d")!, d = ig.createImageData(nx, ny);
    for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
      const v = c.z[j * nx + i], o = ((ny - 1 - j) * nx + i) * 4;
      if (!Number.isFinite(v)) continue;
      const [r, gg, b] = ramp(zhi > zlo ? (v - zlo) / (zhi - zlo) : 0.5);
      d.data[o] = r; d.data[o + 1] = gg; d.data[o + 2] = b; d.data[o + 3] = 255;
    }
    ig.putImageData(d, 0, 0);
    g.save(); g.beginPath(); g.rect(M.l, M.t, w, h); g.clip();
    g.imageSmoothingEnabled = true;
    const cw = w / (nx - 1), ch = h / (ny - 1);
    g.drawImage(img, M.l - cw / 2, M.t - ch / 2, w + cw, h + ch);
    // The lines: dark over the light half of the colours, white over the dark half.
    c.lines.forEach((seg, k) => {
      const t = zhi > zlo ? (c.levels[k] - zlo) / (zhi - zlo) : 0.5;
      g.strokeStyle = t > 0.62 ? "rgba(255,255,255,0.85)" : "rgba(27,39,51,0.7)"; g.lineWidth = 1;
      g.beginPath();
      for (let q = 0; q + 3 < seg.length; q += 4) { g.moveTo(X(seg[q]), Y(seg[q + 1])); g.lineTo(X(seg[q + 2]), Y(seg[q + 3])); }
      g.stroke();
    });
    g.restore();
    // Axes, ticks and titles in the family chart style.
    g.strokeStyle = "#5B6878"; g.lineWidth = 1; g.strokeRect(M.l + 0.5, M.t + 0.5, w - 1, h - 1);
    g.fillStyle = "#3B4859"; g.font = "10px 'IBM Plex Sans', sans-serif";
    g.textAlign = "center"; g.textBaseline = "top";
    for (const t of ticks(x0, x1, Math.max(2, Math.floor(w / 70)))) { const x = X(t); g.fillRect(x, M.t + h, 1, 4); g.fillText(num(t), x, M.t + h + 6); }
    g.textAlign = "right"; g.textBaseline = "middle";
    for (const t of ticks(y0, y1, Math.max(2, Math.floor(h / 40)))) { const y = Y(t); g.fillRect(M.l - 4, y, 4, 1); g.fillText(num(t), M.l - 6, y); }
    g.fillStyle = "#1B2733"; g.font = "11px 'IBM Plex Sans', sans-serif";
    g.textAlign = "center"; g.textBaseline = "bottom";
    g.fillText(`${c.xlabel}${c.xunit ? ` (${c.xunit})` : ""}`, M.l + w / 2, H - 2);
    g.save(); g.translate(12, M.t + h / 2); g.rotate(-Math.PI / 2); g.textBaseline = "middle"; g.fillText(`${c.ylabel}${c.yunit ? ` (${c.yunit})` : ""}`, 0, 0); g.restore();
    // The colour bar, with the levels.
    const bx = M.l + w + 14, bw = 12;
    for (let k = 0; k < h; k++) { const [r, gg, b] = ramp(1 - k / h); g.fillStyle = `rgb(${r},${gg},${b})`; g.fillRect(bx, M.t + k, bw, 1.5); }
    g.strokeStyle = "#5B6878"; g.strokeRect(bx + 0.5, M.t + 0.5, bw - 1, h - 1);
    g.fillStyle = "#3B4859"; g.font = "10px 'IBM Plex Sans', sans-serif"; g.textAlign = "left"; g.textBaseline = "middle";
    const every = Math.max(1, Math.ceil(c.levels.length / Math.max(2, Math.floor(h / 22))));
    c.levels.forEach((l, k) => { if (k % every) return; const y = M.t + h - (l - zlo) / (zhi - zlo) * h; g.fillRect(bx + bw, y, 3, 1); g.fillText(num(l), bx + bw + 5, y); });
    if (c.zunit) { g.textAlign = "left"; g.textBaseline = "bottom"; g.fillText(c.zunit, bx, M.t + h + 26); }
  };
  const move = (e: MouseEvent) => {
    if (p.paper) return;
    const r = cv.getBoundingClientRect(), { w, h } = area(), fx = (e.clientX - r.left - M.l) / w, fy = 1 - (e.clientY - r.top - M.t) / h;
    if (fx < 0 || fx > 1 || fy < 0 || fy > 1) return setTip(null);
    const i = Math.round(fx * (nx - 1)), j = Math.round(fy * (ny - 1)), v = c.z[j * nx + i];
    const u = (s: string) => (s ? ` ${s}` : "");
    setTip({ x: e.clientX - r.left, y: e.clientY - r.top, t: `${c.xlabel} = ${num(c.xs[i])}${u(c.xunit)}, ${c.ylabel} = ${num(c.ys[j])}${u(c.yunit)}: ${c.zlabel} = ${Number.isFinite(v) ? num(v) + u(c.zunit) : "—"}` });
  };
  let ro: ResizeObserver | undefined, gone = false;
  onMount(() => later(() => { if (gone) return; draw(); ro = new ResizeObserver(() => draw()); ro.observe(box); }));
  onCleanup(() => { gone = true; ro?.disconnect(); });
  const png = async () => { const path = await call<string | null>("save_file", { name: "contour.png", data: cv.toDataURL("image/png") }); if (path) toast(`Saved ${path}`, true); };
  return (<>
    <div ref={box} class="plotbox contour" classList={{ paper: p.paper }} onMouseMove={move} onMouseLeave={() => setTip(null)}>
      <Show when={!p.paper}><button class="btn sm pngbtn" onMouseDown={e => e.stopPropagation()} onClick={png} title="Save the plot as a PNG picture"><Icon n="image" />PNG</button></Show>
      <canvas ref={cv} role="img" aria-label={`Contour plot of ${c.zlabel} over ${c.xlabel} and ${c.ylabel}. ${c.caption}`} />
      <Show when={tip()}>{t => <div class="ctip" style={{ left: `${Math.min(t().x + 12, box.clientWidth - 260)}px`, top: `${t().y + 12}px` }}>{t().t}</div>}</Show>
    </div>
    <div class="ccap muted">{c.caption}</div>
  </>);
};

/** A material region: a small datasheet with each property's name, value, range and source. */
export const MaterialView = (p: { m: MatOut }) => (
  <div class="matview">
    <div class="mathead"><b>{p.m.title}</b><span class="muted">{p.m.family}{p.m.des ? ` · ${p.m.des}` : ""} · {p.m.pick === "typical" ? "typical values (middle of each range)" : `${p.m.pick} end of each range`}</span></div>
    <table class="ctable mat"><tbody><For each={p.m.rows}>{r => <tr><td class="l"><Tex s={r.tex} /></td><td class="w">{r.what}</td><td>{r.value}</td><td class="u">{r.unit}</td><td class="rg">{r.range}</td></tr>}</For></tbody></table>
    <div class="matsrc muted">Source: {p.m.sources.join("; ")}.{p.m.draft ? " Typical values for a generic grade, not design values: check the standard or the supplier's datasheet." : ""}{p.m.notes ? ` ${p.m.notes}` : ""}</div>
  </div>
);

/** A table region as worked out: headings as maths, units under them, numbers right-aligned. */
export const TableView = (p: { t: TableOut }) => (
  <table class="ctable">
    <thead>
      <tr><For each={p.t.cols}>{c => <th><span class="sr">{c.name}</span><Show when={c.tex} fallback={<span class="muted">—</span>}><Tex s={c.tex} /></Show></th>}</For></tr>
      <tr class="cu"><For each={p.t.cols}>{c => <th>{c.unit ? `(${c.unit})` : <span class="sr">no unit</span>}{c.formula ? <span class="fx" title={`= ${c.formula}`}> ƒ</span> : ""}</th>}</For></tr>
    </thead>
    <tbody><For each={Array.from({ length: p.t.rows }, (_, i) => i)}>{i => <tr><For each={p.t.cols}>{c => <td classList={{ calc: !!c.formula }}>{c.cells[i] ?? ""}</td>}</For></tr>}</For></tbody>
  </table>
);

/** Export under a table or a study's results (0.2.30): a workbook (.xlsx) or a CSV file, written by the engine. */
const TableExport = (p: { id: number }) => {
  const save = async (xlsx: boolean) => { const path = await call<string | null>("export_table", { id: p.id, xlsx }); if (path) toast(`Saved ${path}`, true); };
  return (
    <div class="texport">
      <button class="btn sm" onMouseDown={e => e.stopPropagation()} title="Save this table as a spreadsheet file, at full precision"
        onClick={e => { e.stopPropagation(); openMenu(e, [{ label: "Workbook (.xlsx)", run: () => save(true) }, { label: "CSV file (.csv)", run: () => save(false) }]); }}><Icon n="csv" />Export ▾</button>
    </div>
  );
};

/** A picture region: the picture at its width and the caption under it. */
export const ImageView = (p: { r: Region }) => (
  <figure class="cimg">
    <Show when={p.r.data?.src} fallback={<div class="muted">No picture yet: double-click to choose one, or paste a picture.</div>}>
      <img src={p.r.data.src} alt={p.r.text} style={{ width: `${p.r.data.width ?? 60}%` }} />
    </Show>
    <Show when={p.r.text.trim()}><figcaption>{p.r.text}</figcaption></Show>
  </figure>
);

