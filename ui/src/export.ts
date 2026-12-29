// Export (0.2.10): the calc sheet as a web page (HTML with MathML, which browsers draw without fonts or scripts)
// and as a .docx document (written by the engine, with equations a word processor can edit). Regions hidden from print are
// left out of both. The window gives the drawn plots as pictures.
import katex from "katex";
import { Region } from "./api";
import { S, out, call, toast, setUnfoldAll } from "./store";

const ml = (tex: string) => katex.renderToString(tex, { output: "mathml", throwOnError: false, strict: false, displayMode: false });
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const ops: Record<string, string> = { "<=": "≤", ">=": "≥", "!=": "≠", "==": "=" };

type Pic = { src: string; w: number; h: number };
const frame = () => new Promise(r => requestAnimationFrame(() => r(null)));

/** The plots as drawn on the sheet: region id → PNG data URL, with the canvas size. Folded sections are shown for a
 *  moment so their plots are drawn too. */
const plots = async () => {
  setUnfoldAll(true);
  try {
    await frame(); await frame();
    const m = new Map<number, Pic>();
    document.querySelectorAll<HTMLCanvasElement>(".cpage .region canvas").forEach(cv => {
      const id = +((cv.closest(".region") as HTMLElement | null)?.dataset.id ?? 0);
      if (id && cv.width) m.set(id, { src: cv.toDataURL("image/png"), w: cv.width, h: cv.height });
    });
    return m;
  } finally { setUnfoldAll(false); }
};

/** Each picture region as an upright PNG (the browser turns photos by their orientation tag, and reads GIF and SVG
 *  too), at most 2000 pixels across. */
const pictures = async () => {
  const m = new Map<number, Pic>();
  for (const r of S().regions.filter(r => r.kind === "image" && !r.hide && r.data?.src)) {
    try {
      const img = new Image(); img.src = r.data.src; await img.decode();
      const k = Math.min(1, 2000 / Math.max(img.naturalWidth || 800, img.naturalHeight || 600));
      const cv = document.createElement("canvas");
      cv.width = Math.max(1, Math.round((img.naturalWidth || 800) * k)); cv.height = Math.max(1, Math.round((img.naturalHeight || 600) * k));
      cv.getContext("2d")!.drawImage(img, 0, 0, cv.width, cv.height);
      m.set(r.id, { src: cv.toDataURL("image/png"), w: cv.width, h: cv.height });
    } catch { /* a picture the browser cannot read: the engine tries its own data */ }
  }
  return m;
};

/** A file name from the sheet's title: no characters or names Windows refuses. */
export const fileName = (ext: string) => {
  let n = (S().title.title || S().name || "calc").replace(/[\u0000-\u001f\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim().replace(/[. ]+$/, "").slice(0, 120);
  if (/^(con|prn|aux|nul|com\d|lpt\d)(\..*)?$/i.test(n)) n = `${n} calc`;
  return `${n || "calc"}.${ext}`;
};

/** One region as HTML. */
const region = (r: Region, pics: Map<number, { src: string }>): string => {
  const o = out()?.calc.regions.find(x => x.id === r.id);
  if (r.kind === "text") {
    if (r.style === "scope") return `<div class="scope"><b>Scope and limits</b>${r.text.split("\n").filter(l => l.trim()).map(l => `<p>${esc(l)}</p>`).join("")}</div>`;
    const tag = r.style === "heading" ? "h2" : r.style === "subheading" ? "h3" : "p";
    return r.text.split("\n").filter(l => l.trim()).map(l => `<${tag} class="${esc(r.style)}">${esc(l)}</${tag}>`).join("");
  }
  if (r.kind === "image") {
    const src = (r.data as { src?: string } | null)?.src;
    return `<figure>${src ? `<img src="${esc(src)}" alt="">` : ""}${r.text.trim() ? `<figcaption>${esc(r.text)}</figcaption>` : ""}</figure>`;
  }
  if (!o) return `<p>${esc(r.text)}</p>`;
  let h = "";
  if (r.kind === "table" && r.text.trim()) h += `<p class="cap">${esc(r.text)}</p>`;
  if (o.latex && r.kind !== "table" && r.kind !== "material") {
    h += `<div class="line${o.input ? " input" : ""}">${ml(o.latex)}`;
    if (o.subst_tex && !o.check) h += ` ${ml(`= ${o.subst_tex}`)}`;
    if (o.result_tex && !o.input && !o.check) h += ` ${ml(o.result_tex.startsWith("\\Rightarrow") ? o.result_tex : `= ${o.result_tex}`)}`;
    if (o.check) h += ` <b class="${o.check.pass ? "pass" : "fail"}">${o.check.pass ? "PASS" : "FAIL"}</b>${o.check.ratio != null ? ` <span class="muted">utilisation ${o.check.ratio.toFixed(2)}</span>` : ""}`;
    if (o.note) h += ` <span class="note">${esc(o.note)}</span>`;
    h += `</div>`;
    if (o.check) h += `<div class="muted">${esc(`${o.check.lhs} ${ops[o.check.op] ?? o.check.op} ${o.check.rhs}`)}</div>`;
    if (o.status) h += `<div class="muted">${esc(o.status)}</div>`;
  }
  const t = o.table;
  if (t) h += `<table><thead><tr>${t.cols.map(c => `<th>${esc(c.name)}${c.unit ? `<br><small>(${esc(c.unit)})</small>` : ""}</th>`).join("")}</tr></thead><tbody>${Array.from({ length: t.rows }, (_, i) => `<tr>${t.cols.map(c => `<td>${esc(c.cells[i] ?? "")}</td>`).join("")}</tr>`).join("")}</tbody></table>`;
  if (t?.source) h += `<p class="muted">${esc(t.source)}</p>`;
  const p = pics.get(r.id);
  if ((o.plot || o.contour) && p) h += `<figure><img src="${p.src}" alt="Plot"></figure>`;
  if (o.contour) h += `<p class="muted">${esc(o.contour.caption)}</p>`;
  const m = o.material;
  if (m) h += `<h3>${esc(m.title)}</h3>${m.des ? `<p class="muted">${esc(m.des)}</p>` : ""}<table><thead><tr><th>Property</th><th>Value</th><th>Range</th><th>Source</th></tr></thead><tbody>${m.rows.map(x => `<tr><td>${esc(x.what)}</td><td>${esc(`${x.value} ${x.unit}`.trim())}</td><td>${esc(x.range)}</td><td>${esc(x.source)}</td></tr>`).join("")}</tbody></table>${m.basis ? `<p class="warn">⚠ ${esc(m.basis)}</p>` : ""}${m.sources.map(x => `<p class="ref">${esc(x)}</p>`).join("")}`;
  if (o.error) h += `<div class="err">⚠ ${esc(o.error.msg)}</div>`;
  if (o.warn) h += `<div class="warn">⚠ ${esc(o.warn)}</div>`;
  return `<section class="r k-${r.kind}">${h}</section>`;
};

/** The summary of checks, as print and the .docx show it (0.2.33): the engine's verdict and every check line,
 *  hidden ones and ones that could not be worked out included. */
const summary = () => {
  const c = out()?.calc;
  if (!c) return "";
  const rows = c.summary.ids.map(id => S().regions.find(r => r.id === id)).filter((r): r is Region => !!r).map(r => {
    const o = out()!.calc.regions.find(x => x.id === r.id), hid = r.hide ? " <small>(hidden in print)</small>" : "";
    if (!o?.check || o.error) return `<tr><td>${esc(r.text)}${hid}</td><td colspan="2" class="err">Could not be worked out: ${esc(o?.error?.msg ?? "no result")}</td><td><b class="fail">NOT WORKED OUT</b></td></tr>`;
    const k = o.check;
    return `<tr><td>${ml(o.latex)}${hid}</td><td>${esc(`${k.lhs} ${ops[k.op] ?? k.op} ${k.rhs}`)}</td><td>${k.ratio != null ? k.ratio.toFixed(2) : ""}</td><td><b class="${k.pass ? "pass" : "fail"}">${k.pass ? "PASS" : "FAIL"}</b></td></tr>`;
  }).join("");
  return `<section class="r"><h2>Summary of checks</h2><p><b class="${c.summary.ok ? "pass" : "fail"}">${esc(c.summary.text)}</b></p>${rows ? `<table>${rows}</table>` : ""}</section>`;
};

/** The sheet as one self-contained web page. */
export const exportHtml = async () => {
  const s = S(), t = s.title, pics = await plots();
  const field = (l: string, v: string) => `<td><small>${l}</small><br>${esc(v || "—")}</td>`;
  const html = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>${esc(t.title || s.name)}</title>
<style>body{font:15px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif;color:#1B2733;max-width:860px;margin:2rem auto;padding:0 1rem}table{border-collapse:collapse;margin:.4rem 0}td,th{border:1px solid #C9D1DA;padding:.25rem .6rem;text-align:left;vertical-align:top}th{background:#F3F5F7}.tb td{min-width:8rem}.tb small{color:#5B6878}h2{margin:1.4rem 0 .3rem}h3{margin:1rem 0 .2rem}.note{color:#5B6878;font-style:italic;margin-left:1rem}.ref{color:#5B6878;font-size:.9em}.input{background:#FFF6E0}.scope{border-left:3px solid #A8650F;background:#FBF6EE;padding:.3rem .7rem;margin:.6rem 0}.scope b{font-size:.75em;letter-spacing:.08em;text-transform:uppercase}.scope p{margin:.15rem 0}.line{margin:.35rem 0}.pass{color:#1E7B34}.fail{color:#B42318}.muted{color:#5B6878;font-size:.9em}.err{color:#B42318}.warn{color:#8A5A00;background:#FBEFD5;padding:.2rem .5rem}figure{margin:.6rem 0}figure img{max-width:100%}.logo{max-height:60px;margin-bottom:.4rem}math{font-size:1.1em}</style></head><body>
${/^data:image\//.test(t.logo) ? `<img class="logo" src="${esc(t.logo)}" alt="">` : ""}
<table class="tb"><tr>${field("Project", t.project)}${field("Calc number", t.number)}${field("Title", t.title || s.name)}${field("Revision", t.rev)}</tr><tr>${field("Prepared by", t.by)}${field("Checked by", t.checked)}${field("Company", t.company)}${field("Date", t.date)}</tr>${t.client ? `<tr>${field("Client", t.client)}</tr>` : ""}</table>
${s.ui?.print?.summary ? summary() : ""}
${s.regions.filter(r => !r.hide && r.style !== "ref").map(r => region(r, pics)).join("\n")}
${s.regions.filter(r => !r.hide && r.style === "ref").map(r => region(r, pics)).join("\n")}
<p class="muted">Made with Datum Calc.</p></body></html>`;
  const path = await call<string | null>("save_file", { name: fileName("html"), data: html });
  if (path) toast(`Saved ${path}`, true);
};

/** The sheet as a .docx document, written by the engine. */
export const exportDocx = async () => {
  const pics = [...await plots(), ...await pictures()].map(([id, p]) => [id, p.src, p.w, p.h]);
  const path = await call<string | null>("export_docx", { plots: pics, name: fileName("docx") });
  if (path) toast(`Saved ${path}`, true);
};
