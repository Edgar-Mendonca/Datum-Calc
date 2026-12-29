// UI tests: the built window (ui/dist) in Chromium with the engine's real output for a small sheet
// (cargo run -p datum-core --example dump > tests_ui/fixture.json) behind a mocked Tauri bridge.
// Run: npm run build:ui && node tests_ui/run.cjs
const { chromium } = require("playwright");
const fs = require("fs"), http = require("http"), path = require("path");
const root = path.join(__dirname, "../ui/dist"), fix = JSON.parse(fs.readFileSync(path.join(__dirname, "fixture.json")));
const types = { ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".woff": "font/woff", ".ttf": "font/ttf", ".html": "text/html" };
const srv = http.createServer((q, r) => {
  const f = path.join(root, q.url === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f, (e, b) => { if (e) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": types[path.extname(f)] ?? "application/octet-stream" }); r.end(b); });
});
let failed = 0;
const check = (name, ok, info = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : "  " + info}`); if (!ok) failed++; };

(async () => {
  await new Promise(ok => srv.listen(0, ok));
  const url = `http://localhost:${srv.address().port}/`;
  const b = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  await p.addInitScript(f => {
    const opts = { autosave: 0, beta: false, theme: "light", openLast: false, units: "SI", digits: 4, paper: "A4", company: "", by: "", logo: "", number: "auto" };
    const m = { ...f, options: opts, startup_file: null, recovery: null, check_update: null, recent: [], version: "test" };
    window.__calls = [];
    window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); if (c in m) return m[c]; if (c === "apply" || c === "history" || c === "new_sheet") return JSON.parse(JSON.stringify(f.state)); return null; } }, event: { listen: async () => () => {} } };
  }, fix);
  const lastApply = () => p.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  await p.goto(url);
  await p.waitForTimeout(600);

  // 1. The app opens on the File page; its sidebar is the Calc amber.
  const bg = await p.$eval(".bs aside", el => getComputedStyle(el).backgroundColor);
  check("File sidebar is amber", bg === "rgb(168, 101, 15)", bg);
  check("File page offers a blank sheet", (await p.textContent(".tiles")).includes("Blank Sheet"));
  // 1a. Home in sections (0.2.23): packs with a picture each, filtered by field chips and a search; the File bar has Import.
  const homePacks = () => p.$$eval(".hsec .tiles:not(.big) .tile", t => t.length);
  check("Home shows every pack with a picture", (await homePacks()) === 39 && (await p.$$(".hsec .tile .pic svg:not(.ic)")).length === 39);
  await p.click(".chips button:text-is('Electrical')"); await p.waitForTimeout(100);
  const elec = await homePacks();
  check("a field chip filters the packs", elec > 0 && elec < 39 && (await p.$$eval(".hsec .tiles:not(.big) .tile em:not(.prelim)", e => e.every(x => x.textContent.startsWith("Electrical")))));
  await p.click(".chips button:text-is('All')"); await p.fill(".psearch", "pump power"); await p.waitForTimeout(100);
  check("the search finds a pack", (await homePacks()) >= 1 && (await p.textContent(".hsec .tiles:not(.big)")).includes("Pump power"));
  await p.fill(".psearch", ""); await p.waitForTimeout(50);
  check("the File bar has Import", (await p.textContent(".bs aside")).includes("Import"));
  // 1b. File › New lists the ten calc packs by field; a click opens one (0.1.3).
  await p.click(".bs aside button:has-text('New')"); await p.waitForTimeout(200);
  check("New lists the thirty-nine calc packs", (await p.$$(".tiles.packs .tile")).length === 39 && (await p.$$eval("h3.packf", h => h.map(x => x.textContent))).join() === "Rotating equipment,Process,Mechanical,Electrical,Control,HVAC");
  await p.click(".tiles.packs .tile:has-text('Pump power')"); await p.waitForTimeout(200);
  check("a pack tile opens that pack", JSON.stringify(await p.evaluate(() => window.__calls.filter(c => c[0] === "new_from_pack").pop())).includes("pump-power"));
  await p.click(".tabs .file").catch(() => {}); await p.waitForTimeout(100);
  await p.click(".bs aside .back"); await p.waitForTimeout(300);

  // 2. The sheet: title block and every region, in order.
  check("title block shows the calc number", (await p.textContent(".tblock")).includes("CALC-001"));
  check("every region shows", (await p.$$(".region")).length === 13);
  check("maths is drawn with KaTeX", (await p.$$(".region .katex")).length >= 9);
  check("the heading shows as text", (await p.textContent(".region.s-heading .rtxt")) === "Pump power and motor size");
  check("inputs are highlighted", (await p.$$(".region.s-input")).length === 4);
  check("the page is A4 wide", Math.abs((await p.$eval(".cpage", e => e.getBoundingClientRect().width)) - 210 * 96 / 25.4) < 2);

  // 3. Click selects, double-click edits, Escape saves the text.
  const r2 = await p.$$(".region");
  await r2[2].click(); await p.waitForTimeout(100);
  check("click selects a region", await r2[2].evaluate(e => e.classList.contains("sel")));
  check("Format tab appears for a selected region", (await p.textContent(".ctxgrp")).includes("Region Tools"));
  await r2[2].dblclick(); await p.waitForTimeout(150);
  check("double-click opens the editor", !!(await p.$(".region.editing textarea")));
  check("the editor holds the typed text", (await p.$eval(".region.editing textarea", t => t.value)) === "H = 45 m");
  await p.$eval(".cpage .region", e => { e.dataset.kept = "1"; });
  await p.keyboard.press("End"); await p.keyboard.type("0"); await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  // The engine sends the whole sheet back; regions that did not change keep their drawn elements (0.2.22: speed).
  check("an edit redraws only what changed", (await p.$eval(".cpage .region", e => e.dataset.kept)) === "1");
  check("Escape saves the edit", (await lastApply()).includes('"Set"') && (await lastApply()).includes("H = 45 m0"), await lastApply());

  // 4. Keys: arrows select, Ctrl+M inserts a math region below, Alt+↓ moves, Delete deletes.
  await p.click(".cpage", { position: { x: 5, y: 5 } }).catch(() => {});
  await (await p.$$(".region"))[1].click();
  await p.keyboard.press("ArrowDown"); await p.waitForTimeout(80);
  check("↓ selects the next region", await (await p.$$(".region"))[2].evaluate(e => e.classList.contains("sel")));
  await p.keyboard.press("Alt+ArrowDown"); await p.waitForTimeout(100);
  check("Alt+↓ moves the region down", (await lastApply()).includes('"Move"') && (await lastApply()).includes('"up":false'), await lastApply());
  await p.keyboard.press("Delete"); await p.waitForTimeout(100);
  check("Delete removes the region", (await lastApply()).includes('"Delete"'), await lastApply());
  await p.keyboard.press("Control+m"); await p.waitForTimeout(150);
  check("Ctrl+M inserts a math region below the selection", (await lastApply()).includes('"Insert"') && (await lastApply()).includes('"kind":"math"') && (await lastApply()).includes('"at":3'), await lastApply());
  await p.keyboard.press("Escape");

  // 4b. Results, checks, errors, plots, the unit menu and the Variables panel (0.1.1).
  const R = i => p.$$(".region").then(r => r[i]);
  check("a result shows with its unit", (await (await R(5)).textContent()).includes("19.61") && (await (await R(5)).textContent()).includes("kW"));
  check("an input does not repeat its value", (await (await R(1)).$$(".res")).length === 0);
  check("a check shows PASS and the utilisation", (await (await R(7)).textContent()).includes("PASS") && (await (await R(7)).textContent()).includes("0.89"));
  check("the PASS badge is green", (await (await R(7)).$eval(".badge", b => getComputedStyle(b).color)) === "rgb(31, 122, 77)");
  const er = await (await R(8)).$(".rerr");
  check("an error shows on its own line", !!er && (await er.textContent()).includes("Cannot add a power and a flow"));
  check("the wrong part of the line is marked", (await (await R(8)).$eval(".marked mark", m => m.textContent)) === "P + Q");
  check("a plot draws a chart", !!(await (await R(9)).$("canvas")) && (await (await R(9)).$eval("canvas", c => c.width)) > 100);
  await (await R(5)).click(); await p.waitForTimeout(80);
  await (await R(5)).$eval(".unitbtn", b => b.click()); await p.waitForTimeout(120);
  check("the unit menu offers hp", (await p.$$eval(".menu button", bs => bs.map(b => b.textContent))).some(t => t.includes("hp")));
  await p.click(".menu button:has-text('hp')"); await p.waitForTimeout(120);
  check("choosing a unit sets the region's unit", (await lastApply()).includes('"field":"unit"') && (await lastApply()).includes('"hp"'), await lastApply());
  // Any unit can be typed: Other unit… (0.1.11).
  await (await R(5)).$eval(".unitbtn", b => b.click()); await p.waitForTimeout(120);
  await p.click(".menu button:has-text('Other unit')"); await p.waitForTimeout(120);
  await p.fill(".dlg input.find", "kN*m/s"); await p.click(".dlg footer .btn.pri"); await p.waitForTimeout(120);
  check("Other unit… sets a typed unit", (await lastApply()).includes('"value":"kN*m/s"'), await lastApply());
  // The pane at the left (0.2.24): Steps lists the calculation in order; a click goes to the line.
  check("the Steps pane is open beside the sheet", (await p.$$(".lpane[data-pane='steps']")).length === 1 && (await p.$eval(".lpane", el => el.getBoundingClientRect().right <= document.querySelector(".canvas").getBoundingClientRect().left + 1)));
  const steps = await p.$$eval(".pstep", rs => rs.map(r => r.textContent));
  check("Steps lists each line with its result, check and error", steps.some(t => t.includes("P = ρ·g·Q·H/η") && t.includes("19.61 kW")) && steps.some(t => t.includes("PASS") && t.includes("0.89")) && steps.some(t => t.includes("error")) && steps.some(t => t.includes("m³/h")), JSON.stringify(steps));
  check("Steps groups the lines under their heading", (await p.$$(".phead")).length >= 1);
  check("the inputs are highlighted in Steps", (await p.$$(".pstep.inp")).length === 4);
  await p.click(".pstep:has-text('P = ρ·g·Q·H/η')"); await p.waitForTimeout(100);
  check("clicking a step selects its line", await (await R(5)).evaluate(e => e.classList.contains("sel")));
  await p.focus(".steps"); await p.keyboard.press("ArrowDown"); await p.waitForTimeout(80);
  check("the arrow keys move from step to step", await (await R(6)).evaluate(e => e.classList.contains("sel")));
  await p.click(".phead"); await p.waitForTimeout(60); await p.click(".phead"); await p.waitForTimeout(60);
  await (await R(0)).click().catch(() => {}); const h0 = await p.$eval(".region.sel", e => [...document.querySelectorAll(".region")].indexOf(e)).catch(() => -1);
  await p.focus(".steps"); await p.keyboard.press("ArrowDown"); await p.waitForTimeout(80);
  const sel1 = await p.$eval(".region.sel", e => [...document.querySelectorAll(".region")].indexOf(e)).catch(() => -1);
  check("from a selected line above the steps, the arrow goes to the next step", sel1 > h0, `${h0} ${sel1}`);
  await p.fill(".pfind", "motor"); await p.waitForTimeout(80);
  check("the search finds the steps with a name", (await p.$$(".pstep")).length === 2);
  await p.fill(".pfind", ""); await p.waitForTimeout(50);
  await p.click(".side button:has-text('Variables')"); await p.waitForTimeout(120);
  const vars = await p.$$eval(".lpane .vlist tr", rs => rs.map(r => r.textContent));
  check("the Variables pane lists every name with its value", vars.length === 9 && vars.some(v => v.includes("19.61") && v.includes("kW")), JSON.stringify(vars));
  await p.click(".lpane .vlist tr:nth-child(2)"); await p.waitForTimeout(100);
  check("clicking a variable selects its line", await (await R(2)).evaluate(e => e.classList.contains("sel")));
  check("a variable shows where it is used", /Defined in step 2, used in step/.test(await p.textContent(".vwhere")), await p.textContent(".vwhere"));
  await p.click(".side button:has-text('Checks')"); await p.waitForTimeout(120);
  check("the Checks pane counts the checks and lists the errors", (await p.textContent(".lpane")).includes("1 of 1 pass") && (await p.textContent(".lpane")).includes("1 line with errors"));
  check("the sidebar marks Checks with the lines that need a look", (await p.textContent(".side .sbadge")) === "1");
  await p.click(".side button:has-text('Checks')"); await p.waitForTimeout(100);
  check("clicking the open pane closes it", (await p.$$(".lpane")).length === 0);
  await p.keyboard.press("Control+b"); await p.waitForTimeout(100);
  check("Ctrl+B opens it again", (await p.$$(".lpane[data-pane='checks']")).length === 1);
  check("the status bar counts the checks", (await p.textContent(".status")).includes("1/1 checks pass"));

  // 4c. Tables, pictures, paste and the units list (0.1.2).
  const tb = await R(10);
  check("a table shows its headings, units and worked-out column", (await tb.$$("thead .katex")).length === 3 && (await tb.textContent()).includes("(kW)") && (await tb.$$eval("tbody tr:nth-child(3) td", t => t.map(x => x.textContent))).join("|") === "100|40|10.9");
  await tb.dblclick(); await p.waitForTimeout(150);
  check("double-click opens the table editor", !!(await p.$(".teditor")));
  const c = await p.$('.teditor input[data-r="1"][data-c="1"]'); await c.fill("57"); await p.keyboard.press("Enter"); await p.waitForTimeout(80);
  check("Enter moves down a row in the table", await p.evaluate(() => document.activeElement?.dataset.r === "2"));
  await p.keyboard.press("Enter"); await p.waitForTimeout(80);
  check("Enter on the last row adds a row", (await p.$$(".teditor tbody tr")).length === 4);
  await p.click('.teditor input[data-r="0"][data-c="1"]'); await p.click(".side button:has-text('Symbols')"); await p.waitForTimeout(100);
  await p.click(".psym button:text-is('π')"); await p.waitForTimeout(120);
  check("a symbol clicked while a table cell is edited goes into the cell", !!(await p.$(".teditor")) && (await p.$eval('.teditor input[data-r="0"][data-c="1"]', i => i.value)).includes("pi"));
  await p.click(".side button:has-text('Symbols')"); await p.waitForTimeout(80);
  await p.click(".teditor .btn.pri"); await p.waitForTimeout(150);
  const ta = await lastApply();
  check("Done saves the table as one change", ta.includes('"Batch"') && ta.includes('"57"') && ta.includes('"field":"data"'), ta);
  check("a picture shows with its caption", !!(await (await R(11)).$("img")) && (await (await R(11)).textContent()).includes("Free-body diagram"));
  await (await R(11)).click(); await p.waitForTimeout(80);
  await p.click(".ctxgrp button"); await p.waitForTimeout(80);
  await p.click(".ribbon button:has-text('75 %')"); await p.waitForTimeout(100);
  check("Format › Picture sets its size", (await lastApply()).includes('"width":75'), await lastApply());
  await p.evaluate(() => { const dt = new DataTransfer(); dt.setData("text/plain", "a = 2 m\ncheck a < 3 m"); document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true })); }); await p.waitForTimeout(150);
  const pa = await lastApply();
  check("pasting text adds one region per line", pa.includes('"a = 2 m"') && pa.includes('"kind":"check"'), pa);
  await p.evaluate(async () => { const dt = new DataTransfer(); const b = await (await fetch("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")).blob(); dt.items.add(new File([b], "p.png", { type: "image/png" })); document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true })); }); await p.waitForTimeout(300);
  check("pasting a picture adds a picture region", (await lastApply()).includes('"kind":"image"') && (await lastApply()).includes("data:image/png"), (await lastApply()).slice(0, 120));
  await p.click(".tabs > button:text-is('Units')"); await p.waitForTimeout(80);
  await p.click(".ribbon button:has-text('All Units')"); await p.waitForTimeout(200);
  check("Units › All Units opens the Units pane, units grouped by kind", (await p.$$(".lpane[data-pane='units']")).length === 1 && (await p.$$eval(".lpane .pgrp", h => h.map(x => x.textContent))).some(t => t.startsWith("▸ Pressure")));
  await p.fill(".pfind", "psi"); await p.waitForTimeout(80);
  check("the Units pane searches", (await p.$$eval(".pfn.unit code", c => c.map(x => x.textContent))).includes("psi"));
  await p.fill(".pfind", ""); await p.keyboard.press("Escape");

  // 5. Ribbon: the seven tabs, symbols type into the editor, no sideways scrolling.
  const tabs = await p.$$eval(".tabs > button:not(.file):not(.ribmin)", bs => bs.map(b => b.textContent));
  check("ribbon tabs", JSON.stringify(tabs) === JSON.stringify(["Home", "Insert", "Math", "Engineering", "Units", "Check", "View", "Help"]), JSON.stringify(tabs));
  await (await p.$$(".region"))[3].dblclick(); await p.waitForTimeout(120);
  await p.click(".side button:has-text('Symbols')"); await p.waitForTimeout(100);
  await p.click(".psym button:text-is('σ')"); await p.waitForTimeout(80);
  check("a Greek letter in the Symbols pane types its name into the editor", (await p.$eval(".region.editing textarea", t => t.value)).endsWith("sigma"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await (await R(6)).dblclick(); await p.waitForTimeout(120);
  await p.$eval(".region.editing textarea", t => { t.selectionStart = t.selectionEnd = 3; });
  await p.mouse.click(900, 860); await p.waitForTimeout(100);
  await (await R(6)).click(); await p.waitForTimeout(80);
  await p.click(".psym button:text-is('√')"); await p.waitForTimeout(150);
  const ed6 = await p.$eval(".region.editing textarea", t => [t.value, t.selectionStart, [...document.querySelectorAll(".region")].indexOf(t.closest(".region"))]).catch(e => [String(e)]);
  check("with no line being edited, a symbol goes into the selected line where its cursor was", ed6[2] === 6 && ed6[0].indexOf("sqrt()") === 3 && ed6[1] === 8, JSON.stringify(ed6));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await (await R(5)).click(); await p.waitForTimeout(80);
  await p.click(".side button:has-text('Functions')"); await p.waitForTimeout(150);
  const nIns = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && JSON.stringify(c[1]).includes('"Insert"')).length);
  await p.click(".pfn:has-text('check a ≤ b')"); await p.waitForTimeout(150);
  const insS = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && JSON.stringify(c[1]).includes('"Insert"')).map(c => JSON.stringify(c[1])));
  const st = await p.$eval(".region.editing textarea", t => [t.value, [...document.querySelectorAll(".region")].indexOf(t.closest(".region"))]).catch(e => [String(e)]);
  check("a statement starts a new line below the selected one, which is left as it was", insS.length === nIns + 1 && insS[nIns].includes('"at":6') && st[0].endsWith("check  <= ") && st[1] !== 5, JSON.stringify([st, insS.slice(nIns)]));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".side button:has-text('Functions')"); await p.waitForTimeout(100);
  await p.click(".side button:has-text('Functions')"); await p.waitForTimeout(150);
  await p.fill(".pfind", "pressure drop"); await p.waitForTimeout(100);
  check("the Functions pane finds a function by what it does", (await p.textContent(".lpane")).includes("pipe_dp"));
  await p.fill(".pfind", "natural frequencies"); await p.waitForTimeout(100);
  check("the Functions pane has the curves, grids and eigenvalues (0.2.26)", (await p.textContent(".lpane")).includes("Interpolation and eigenvalues") && (await p.textContent(".lpane")).includes("eig(A) or eig(K, M)"));
  await p.fill(".pfind", "confidence interval"); await p.waitForTimeout(100);
  check("the Functions pane has the statistics (0.2.27)", (await p.textContent(".lpane")).includes("Statistics") && (await p.textContent(".lpane")).includes("tinv(p, ν)"));
  await p.fill(".pfind", "parameter study"); await p.waitForTimeout(100);
  check("the Functions pane lists the study statement", (await p.textContent(".lpane")).includes("study results for x in a .. b"));
  await p.fill(".pfind", "pressure drop"); await p.waitForTimeout(100);
  await (await R(6)).click(); await p.waitForTimeout(80);
  await p.click(".pfn:has-text('pipe_dp')"); await p.waitForTimeout(150);
  check("a function goes in with its argument places, the cursor in the first", await p.$eval(".region.editing textarea", t => t.value.includes("pipe_dp(, , , , , )") && t.value.slice(0, t.selectionStart).endsWith("pipe_dp(")).catch(() => false));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click(".tabs > button:text-is('Engineering')"); await p.waitForTimeout(100);
  await p.click(".ribbon button:has-text('Electrical')"); await p.waitForTimeout(100);
  check("Engineering › a field lists its functions by what they give", (await p.textContent(".menu")).includes("isc3") && (await p.$$(".menu button")).length > 10);
  await p.keyboard.press("Escape"); await p.mouse.click(900, 700); await p.waitForTimeout(80);
  await p.click(".side button:has-text('Steps')"); await p.waitForTimeout(100);
  for (const t of tabs) {
    await p.click(`.tabs > button:text-is('${t}')`); await p.waitForTimeout(60);
    const over = await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth);
    check(`${t} tab fits without scrolling`, over <= 1, String(over));
  }
  await p.setViewportSize({ width: 960, height: 700 }); await p.waitForTimeout(200);
  await p.click(".tabs > button:text-is('Math')"); await p.waitForTimeout(150);
  check("Math tab fits at 960 px", (await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth)) <= 1);
  await p.click(".tabs > button:text-is('Engineering')"); await p.waitForTimeout(150);
  check("Engineering tab fits at 960 px", (await p.$eval(".ribbon", r => r.scrollWidth - r.clientWidth)) <= 1);
  await p.setViewportSize({ width: 1440, height: 900 });

  // 5b. Right-click a region: Copy Result; Export › CSV holds the inputs, results and checks (0.1.3).
  await p.evaluate(() => { window.__clip = ""; navigator.clipboard.writeText = async t => { window.__clip = t; }; });
  await (await R(5)).click({ button: "right" }); await p.waitForTimeout(120);
  await p.click(".menu button:has-text('Copy Result')"); await p.waitForTimeout(120);
  check("Copy Result copies the value with its unit", (await p.evaluate(() => window.__clip)) === "19.61 kW", await p.evaluate(() => window.__clip));
  await p.click(".tabs .file"); await p.waitForTimeout(120);
  await p.click(".bs aside button:has-text('Export')"); await p.waitForTimeout(150);
  await p.click(".tile:has-text('Inputs and results')"); await p.waitForTimeout(200);
  const csv = await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").pop()?.[1]);
  check("CSV export lists inputs, results and checks", !!csv && csv.name.endsWith(".csv") && csv.data.startsWith("Name,Value,Unit,Kind") && csv.data.includes("Q,120,m³/h,input") && csv.data.includes("P,19.61,kW,result") && csv.data.includes("PASS"), JSON.stringify(csv).slice(0, 300));
  await p.click(".bs aside .back"); await p.waitForTimeout(150);

  // 5c. View › Numbers saves the setting with the sheet; the side panel lists every check (0.1.5).
  await p.click(".tabs > button:text-is('View')"); await p.waitForTimeout(80);
  await p.click(".ribbon button:has-text('Numbers')"); await p.waitForTimeout(120);
  check("View › Numbers turns on the substituted line", (await lastApply()).includes('"field":"subst"') && (await lastApply()).includes('"value":true'), await lastApply());
  await p.click(".side button:has-text('Checks')"); await p.waitForTimeout(100);
  check("the Checks pane lists the checks with their badges", (await p.$$(".lpane .vchecks tr")).length === 1 && (await p.textContent(".lpane .vchecks")).includes("PASS"));
  await p.click(".lpane .vchecks tr"); await p.waitForTimeout(100);
  check("clicking a listed check selects it", await (await R(7)).evaluate(e => e.classList.contains("sel")));
  const badgeW = await p.$eval(".lpane .vchecks .badge", b => b.scrollWidth <= b.clientWidth + 1);
  check("the check badge in the panel is not cut", badgeW);

  // 5d. Figures per sheet, Duplicate, Insert Above (0.1.6).
  await p.click(".tabs > button:text-is('View')"); await p.waitForTimeout(80);
  await p.click(".figs button:text-is('5')"); await p.waitForTimeout(100);
  check("View › Figures sets the sheet's significant figures", (await lastApply()).includes('"field":"digits"') && (await lastApply()).includes('"value":5'), await lastApply());
  await (await R(5)).click(); await p.keyboard.press("Control+d"); await p.waitForTimeout(120);
  const dup = await lastApply();
  check("Ctrl+D duplicates the region below it with its style and unit", dup.includes('"Batch"') && dup.includes('"at":6') && dup.includes("rho*g*Q*H/eta") && dup.includes('"field":"unit"'), dup);
  await (await R(5)).click(); await p.keyboard.press("Control+Shift+m"); await p.waitForTimeout(120);
  check("Ctrl+Shift+M inserts a math region above", (await lastApply()).includes('"Insert"') && (await lastApply()).includes('"at":5'), await lastApply());
  await p.keyboard.press("Escape"); await p.waitForTimeout(80);

  // 6. ? help opens a card.
  await p.click(".tabs > button:text-is('Home')");
  await p.click(".grp .cap .help"); await p.waitForTimeout(120);
  check("? opens a help card", (await p.textContent(".dlg .helpcard")).length > 20);
  await p.keyboard.press("Escape");

  // 7. Title block dialog sends one edit per changed field.
  await p.click(".tblock"); await p.waitForTimeout(150);
  const inputs = await p.$$(".dlg .form input");
  await inputs[3].fill("E. Engineer"); await p.click(".dlg .btn.pri"); await p.waitForTimeout(150);
  check("title block edit", (await lastApply()).includes('"field":"by"') && (await lastApply()).includes("E. Engineer"), await lastApply());

  // 8. Options: each label sits left of its control.
  await p.click(".tabs .file"); await p.waitForTimeout(150);
  await p.click(".bs aside button:has-text('Options')"); await p.waitForTimeout(200);
  const bad = await p.$$eval(".opt", os => os.filter(o => o.children[0].getBoundingClientRect().right > o.children[1].getBoundingClientRect().left + 1).length);
  check("Options labels sit left of their controls", bad === 0 && (await p.$$(".opt")).length >= 8, String(bad));

  // 9. Print: a preview page with the title block; printing lays out the same pages at A4.
  await p.click(".bs aside button:has-text('Print')"); await p.waitForTimeout(500);
  const n = (await p.$$(".pprev .ppage")).length;
  check("print preview shows the pages with the title block on each", n >= 2 && (await p.$$(".pprev .ptb")).length === n && (await p.textContent(".pprev .ptb")).includes("CALC-001") && (await p.textContent(".pprev .pcfoot")).includes(`Page 1 of ${n}`), String(n));
  check("references print at the end under their heading", (await p.$$eval(".pprev .ppage", ps => ps[ps.length - 1].textContent)).includes("References"));
  check("no region is cut at a page edge", await p.$$eval(".pprev .pbody", bs => bs.every(b => b.scrollHeight <= b.clientHeight + 1)));
  check("the printed sheet shows the maths and the PASS badge", (await p.$$(".pprev .katex")).length >= 9 && (await p.textContent(".pprev")).includes("PASS"));
  await p.click(".pset label.chk:has-text('Summary of checks')"); await p.waitForTimeout(150);
  check("Print › Summary of checks is saved with the sheet", (await lastApply()).includes('"Ui"') && (await lastApply()).includes('"summary":true'), await lastApply());
  check("the printed sheet hides the unit buttons", (await p.$$(".pprev .unitbtn, .pprev .pngbtn")).length === 0);
  await p.evaluate(() => { window.print = () => { window.__printed = [document.querySelectorAll("#printroot .ppage").length, [...document.querySelectorAll("style")].map(s => s.textContent).find(t => t.includes("@page")) || ""]; }; });
  await p.click(".pbtns .btn"); await p.waitForTimeout(500);
  const pr = await p.evaluate(() => window.__printed);
  check("Print renders every page at the paper size", pr && pr[0] === n && /size: 210mm 297mm/.test(pr[1]), JSON.stringify(pr));
  await p.click(".bs aside .back"); await p.waitForTimeout(150);

  // 10. Tell Me finds commands.
  await p.keyboard.press("Control+k"); await p.waitForTimeout(120);
  await p.keyboard.type("title"); await p.waitForTimeout(80);
  check("Tell Me finds the title block", (await p.textContent(".pal .pl")).includes("Title block"));
  await p.keyboard.press("Escape");

  // 11. Dark theme keeps the page white-ish and the text readable.
  await p.evaluate(() => { document.documentElement.dataset.theme = "dark"; }); await p.waitForTimeout(100);
  const ink = await p.$eval(".region .rtxt", e => getComputedStyle(e).color);
  check("sheet text stays dark on the page in dark theme", ink === "rgb(27, 39, 51)", ink);

  // 12. A region that cannot be drawn shows a note; the rest of the window still works (0.1.6).
  const p2 = await b.newPage({ viewport: { width: 1440, height: 900 } });
  const broken = JSON.parse(JSON.stringify(fix.state));
  broken.calc.regions[7].check.ratio = "not a number";
  broken.calc.regions[9].plot = { xs: null, series: null };
  broken.sheet.ui = { print: { summary: true } };
  await p2.addInitScript(st => { window.__TAURI__ = { core: { invoke: async c => c === "state" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null }, event: { listen: async () => () => {} } }; }, broken);
  await p2.goto(url); await p2.waitForTimeout(500); await p2.click(".bs aside .back"); await p2.waitForTimeout(400);
  check("a region that cannot be drawn shows a note instead of blanking the window", (await p2.$$(".region")).length === 13 && (await p2.textContent(".cpage")).includes("could not be shown") && (await p2.$$(".region .katex")).length > 8);
  await p2.keyboard.press("Control+p"); await p2.waitForTimeout(500);
  check("the print summary lists the checks first", (await p2.textContent(".pprev .psum")).includes("Summary of checks"));
  await p2.close();
  {
    // Data safety (0.2.34): a workbook with several sheets asks which; the table keeps its source; a damaged file says
    // what was lost; a file changed elsewhere asks before it is saved over.
    const pd = await b.newPage({ viewport: { width: 1280, height: 1000 } });
    await pd.addInitScript(([st, tin]) => {
      window.__calls = [];
      const damaged = { ...JSON.parse(JSON.stringify(st)), path: null, dirty: true, notes: ["Region 2 (“check P <= 20 kW”) could not be read and was left out."] };
      window.__TAURI__ = { core: { invoke: async (c, a) => {
        window.__calls.push([c, a]);
        if (c === "import_table") return a && a.sheet ? { ...tin, source: { file: "pump.xlsx", sheet: a.sheet, range: "B3:C8", formulas: 0, read: "today" } } : { choose: ["Pump", "Motor"], path: "C:/data/pump.xlsx" };
        if (c === "open") return damaged;
        if (c === "save") throw "The file on disk is not the version this sheet was opened from: it was changed by another window or program, or this sheet was recovered.";
        return c === "state" || c === "apply" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null;
      } }, event: { listen: async () => () => {} } };
    }, [fix.state, fix.tabin]);
    await pd.goto(url); await pd.waitForTimeout(600); if (await pd.$(".bs aside .back")) { await pd.click(".bs aside .back"); await pd.waitForTimeout(300); }
    await pd.click(".tabs > button:text-is('Insert')"); await pd.waitForTimeout(80);
    await pd.click(".ribbon button:has-text('From File')"); await pd.waitForTimeout(250);
    const asked = await pd.$$eval(".dlg .sheetpick button", bs => bs.map(x => x.textContent));
    await pd.click(".dlg .sheetpick button:text-is('Motor')"); await pd.waitForTimeout(250);
    const ins = await pd.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop()?.[1] ?? null));
    check("a workbook with several sheets asks which, and the table keeps its source", JSON.stringify(asked) === JSON.stringify(["Pump", "Motor"]) && ins.includes('"sheet":"Motor"') && ins.includes('"file":"pump.xlsx"'), JSON.stringify(asked) + ins.slice(0, 200));
    await pd.keyboard.press("Control+o"); await pd.waitForTimeout(300);
    const dmg = await pd.textContent(".dlg");
    check("a damaged file opens as an unsaved copy and says what was lost", dmg.includes("The file was damaged") && dmg.includes("unsaved copy") && dmg.includes("Region 2"), dmg.slice(0, 200));
    await pd.keyboard.press("Escape"); await pd.waitForTimeout(100);
    await pd.keyboard.press("Control+s"); await pd.waitForTimeout(300);
    const conflict = await pd.textContent(".dlg");
    check("saving over a file changed elsewhere asks first", conflict.includes("The file changed on disk") && conflict.includes("Save Anyway") && conflict.includes("Save As"), conflict.slice(0, 200));
    await pd.close();
  }
  {
    // The print summary is the engine's (0.2.33): a hidden failing check and one that cannot be worked out are counted
    // and listed, never an "All pass"; the status bar counts the same.
    const ps = await b.newPage({ viewport: { width: 1280, height: 1000 } });
    await ps.addInitScript(st => { window.__TAURI__ = { core: { invoke: async c => c === "state" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null }, event: { listen: async () => () => {} } }; }, fix.summary);
    await ps.goto(url); await ps.waitForTimeout(500); if (await ps.$(".bs aside .back")) { await ps.click(".bs aside .back"); await ps.waitForTimeout(300); }
    const bar = await ps.textContent("footer.status");
    await ps.keyboard.press("Control+p"); await ps.waitForTimeout(500);
    const sum = await ps.textContent(".pprev .psum");
    check("the print summary counts hidden checks and checks that cannot be worked out", sum.includes("1 of 3 checks fails; 1 of 3 could not be worked out. 1 check is hidden in print.") && sum.includes("(hidden in print)") && sum.includes("NOT WORKED OUT") && !sum.includes("All") && bar.includes("1/3 checks pass"), sum.slice(0, 300) + " | " + bar);
    await ps.close();
  }

  // 13. Complex values in polar form, with their numbers, draw without a KaTeX error; View › Polar turns it off (0.1.8).
  const p3 = await b.newPage({ viewport: { width: 1440, height: 900 } });
  p3.on("pageerror", e => errors.push(String(e)));
  await p3.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, fix.ac);
  await p3.goto(url); await p3.waitForTimeout(500); await p3.click(".bs aside .back"); await p3.waitForTimeout(400);
  const acText = await p3.textContent(".cpage");
  check("complex results draw in polar form", acText.includes("∠") && (await p3.$$(".cpage .katex-error")).length === 0 && (await p3.$$(".cpage .region .katex")).length > 20, String((await p3.$$(".cpage .katex-error")).length));
  check("the AC pack passes both checks", (await p3.$$(".cpage .badge.pass")).length === 2, String((await p3.$$(".cpage .badge.pass")).length));
  await p3.click(".tabs > button:text-is('View')"); await p3.waitForTimeout(100);
  await p3.click(".ribbon button:has-text('Polar')"); await p3.waitForTimeout(120);
  const acApply = await p3.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  check("View › Polar turns polar form off", acApply.includes('"field":"polar"') && acApply.includes('"value":false'), acApply);
  await p3.close();

  // 13b. The RC filter: Bode plots with a log frequency axis draw; the Complex keys type j and ∠ (0.1.11).
  const p6 = await b.newPage({ viewport: { width: 1440, height: 1400 } });
  p6.on("pageerror", e => errors.push(String(e)));
  await p6.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, fix.rc);
  await p6.goto(url); await p6.waitForTimeout(500); await p6.click(".bs aside .back"); await p6.waitForTimeout(600);
  const bode = [(await p6.$$(".cpage canvas")).length, (await p6.$$(".cpage .katex-error")).length, /log[\s\u00a0]scale/.test(await p6.textContent(".cpage")), (await p6.$$(".cpage .rerr")).length];
  check("Bode plots draw on a log frequency axis", bode[0] === 2 && bode[1] === 0 && bode[2] && bode[3] === 0, JSON.stringify(bode));
  await p6.click(".tabs > button:text-is('Math')"); await p6.waitForTimeout(100);
  check("the Math tab opens the Symbols pane, with the complex keys", (await p6.click(".ribbon .rb:has-text('Symbols')"), await p6.$$eval(".lpane .psym button", bs => bs.map(b => b.textContent))).filter(t => ["j", "∠", "dB"].includes(t)).length === 3);
  await p6.close();

  // 13c. Exact maths: algebra results and fractions draw; View › Fractions and the Algebra keys (0.2.0).
  const p7 = await b.newPage({ viewport: { width: 1440, height: 900 } });
  p7.on("pageerror", e => errors.push(String(e)));
  await p7.addInitScript(([st, lists]) => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "lists" ? lists : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, [fix.alg, fix.lists]);
  await p7.goto(url); await p7.waitForTimeout(500); await p7.click(".bs aside .back"); await p7.waitForTimeout(500);
  const algText = (await p7.textContent(".cpage")).replace(/[\s  ]/g, "");
  check("algebra results draw as maths", algText.includes("x2+2x+1") && algText.includes("(2x+1)(x−1)") && algText.includes("(x+1)3") && (await p7.$$(".cpage .katex-error")).length === 0 && (await p7.$$(".cpage .rerr")).length === 0, algText.slice(0, 300));
  check("a fraction draws as a fraction", (await p7.$$(".cpage .katex .mfrac")).length >= 2);
  check("a matrix draws in brackets with its unit", (await p7.$$(".cpage .katex .mtable")).length >= 3 && algText.includes("kN/m"), algText.slice(-200));
  check("a program draws line by line with its keywords and result", (await p7.$$(".cpage .k-program .katex")).length >= 1 && algText.includes("for") && algText.includes("break") && algText.includes("s=10"), algText.slice(-160));
  // Editing a program: Tab indents the selected lines, Shift+Tab takes the indent away, Ctrl+Z undoes (0.2.5).
  await p7.locator(".cpage .k-program").dblclick(); await p7.waitForTimeout(150);
  const ed = p7.locator(".cpage .k-program textarea.redit");
  await ed.evaluate(t => t.setSelectionRange(0, t.value.indexOf("\n", 6)));
  await p7.keyboard.press("Tab");
  const tabbed = await ed.inputValue();
  await p7.keyboard.press("Shift+Tab");
  const back = await ed.inputValue();
  await p7.keyboard.press("Tab"); await p7.keyboard.press("Control+z");
  check("Tab indents selected program lines, Shift+Tab outdents, Ctrl+Z undoes", tabbed.startsWith("  s = 0\n  for i in 1 .. 10\n") && back.startsWith("s = 0\nfor i in") && (await ed.inputValue()) === back, JSON.stringify([tabbed.slice(0, 40), back.slice(0, 30)]));
  await p7.keyboard.press("Escape"); await p7.waitForTimeout(100);
  await p7.click(".tabs > button:text-is('Math')"); await p7.waitForTimeout(100); const rib7 = await p7.$$eval(".ribbon .rb", bs => bs.map(b => b.textContent));
  check("the Math tab has the Calculus buttons, and an integral draws as ∫ with its result", ["Integral", "Derivative", "Polynomial Roots"].every(t => rib7.includes(t)) && algText.includes("∫") && algText.includes("=9"), algText.slice(-80));
  check("the Math tab has the Algebra buttons", ["Simplify", "Expand", "Factor"].every(t => rib7.includes(t)));
  check("the Math tab has the Curves and Matrices buttons", ["Spline", "Grid Value", "Eigenvalues"].every(t => rib7.includes(t)));
  check("the Math tab has the Statistics buttons and Parameter Study", ["Median", "Normal", "Parameter Study"].every(t => rib7.includes(t)));
  await p7.click(".tabs > button:text-is('Engineering')"); await p7.waitForTimeout(100);
  const fieldMenu = async l => { await p7.click(`.ribbon .rb:has-text("${l}")`); await p7.waitForTimeout(60); const ks = await p7.$$eval(".menu button", bs => bs.map(b => b.textContent)); await p7.keyboard.press("Escape"); return ks.join(" "); };
  const has = (ks, ns) => ns.every(n => ks.includes(n));
  check("the Engineering tab has the Properties menu, and properties draw with their fluid", has(await fieldMenu("Properties"), ["water_h", "water_psat", "gas_cp"]) && algText.includes("3214kJ/kg") && algText.includes("CO2") && (await p7.$$(".cpage .katex-error")).length === 0, algText.slice(-200));
  check("the Engineering tab has the HVAC menu, and a dew point shows", has(await fieldMenu("HVAC"), ["psy_w", "psy_dew", "deq_rect"]) && algText.includes("=20.28∘C"), algText.slice(-120));
  check("the Engineering tab has the Mechanical menu, and a von Mises stress shows", has(await fieldMenu("Mechanical"), ["vonmises", "buckling", "l10_ball"]) && algText.includes("=149.3MPa"), algText.slice(-120));
  check("the Engineering tab has the Electrical menu, and a short-circuit current shows", has(await fieldMenu("Electrical"), ["isc3", "vdrop3", "symcomp"]) && algText.includes("=27.55kA"), algText.slice(-120));
  check("the Engineering tab has the Heat menu, and an effectiveness shows", has(await fieldMenu("Heat"), ["lmtd", "eff_counter", "nu_dittus", "erf"]) && algText.includes("=0.5647"), algText.slice(-120));
  check("the Engineering tab has the Flow menu, and a pipe's pressure drop shows", has(await fieldMenu("Flow"), ["pipe_dp", "fdarcy", "orifice_m", "wavespeed"]) && algText.includes("=35.42kPa"), algText.slice(-120));
  check("the Engineering tab has the Signals menu, and a sampled signal's dominant frequency shows", has(await fieldMenu("Signals"), ["spectrum", "rms", "thd", "filter"]) && algText.includes("fpeak") && algText.includes("=50Hz"), algText.slice(-120));
  check("the Engineering tab has the Dynamics menu; poles show in pairs and the step response draws", has(await fieldMenu("Dynamics"), ["step", "poles", "overshoot", "pm"]) && algText.includes("1.732j") && (await p7.$$(".cpage .region canvas")).length >= 1, algText.slice(-160));
  {
    // A contour plot draws its grid with the levels' colours, and says where the least and greatest values are.
    const cr = await p7.$(".cpage .region[data-id='24']");
    const px = cr && await cr.$eval("canvas", c => { const g = c.getContext("2d"), d = g.getImageData(Math.round(c.width * 0.3), Math.round(c.height * 0.5), 1, 1).data; return [c.width, d[0], d[1], d[2]]; });
    const cap = cr ? await cr.textContent() : "";
    check("a contour plot draws its colours and gives the least and greatest values", !!px && px[0] > 200 && px[3] > px[0 + 1] - 1 && px[1] < 250 && cap.includes("Least 0 at x = 0, y = 0") && cap.includes("greatest 8"), JSON.stringify(px) + cap.slice(-120));
  }
  await p7.click(".tabs > button:text-is('View')"); await p7.waitForTimeout(100);
  await p7.click(".ribbon button:has-text('Fractions')"); await p7.waitForTimeout(120);
  const fr = await p7.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  check("View › Fractions turns fractions off", fr.includes('"field":"exact"') && fr.includes('"value":false'), fr);
  await p7.close();

  // 13d. A material region: the datasheet draws; double-click opens the picker on the real library; a search and a
  // click keep the material with its values; Insert › Material is on the ribbon (0.2.1).
  const lib = fs.readFileSync(path.join(__dirname, "../crates/core/data/materials.json"), "utf8");
  const p8 = await b.newPage({ viewport: { width: 1440, height: 1000 } });
  p8.on("pageerror", e => errors.push(String(e)));
  await p8.addInitScript(([st, lib]) => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "materials" ? lib : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, [fix.mat, lib]);
  await p8.goto(url); await p8.waitForTimeout(500); await p8.click(".bs aside .back"); await p8.waitForTimeout(500);
  check("a material region draws its datasheet", (await p8.$$(".cpage .matview .ctable.mat tr")).length >= 10 && (await p8.textContent(".cpage .matview")).includes("Structural steel, EN S355") && (await p8.textContent(".cpage .matview .rwarn")).includes("not design values") && (await p8.$$(".cpage .katex-error")).length === 0);
  check("its names work in the lines below", (await p8.$$(".cpage .badge.pass")).length === 1 && (await p8.click(".side button:has-text('Variables')"), await p8.textContent(".lpane")).includes("360"));
  await p8.dblclick(".cpage .region.k-material"); await p8.waitForTimeout(400);
  // Renaming a region that names only its material's id keeps the material (review of 0.2.1).
  await p8.fill(".matedit input.matname", "s355 "); await p8.dispatchEvent(".matedit input.matname", "change"); await p8.waitForTimeout(150);
  const renamed = await p8.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  check("renaming keeps the material", renamed.includes('"id":"steel-s355"') && renamed.includes('"mat":{') && renamed.includes('"name":"s355"'), renamed.slice(0, 200));
  await p8.fill(".matedit input.matname", "steel"); await p8.dispatchEvent(".matedit input.matname", "change"); await p8.waitForTimeout(150);
  const all = (await p8.$$(".matlist button")).length;
  await p8.fill(".matedit input.find", "6061"); await p8.waitForTimeout(150);
  const found = await p8.$$eval(".matlist button", bs => bs.map(b => b.textContent));
  check("the picker lists the library and finds by search", all >= 250 && found.length >= 1 && found.every(t => t.includes("6061")), `${all} ${JSON.stringify(found)}`);
  await p8.click(".matlist button"); await p8.waitForTimeout(150);
  const picked = await p8.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  check("a click keeps the material with its values in the sheet", picked.includes('"field":"data"') && picked.includes('"id":"al-6061-t6"') && picked.includes('"mat":{') && picked.includes('"name":"aluminium"'), picked.slice(0, 300));
  await p8.click(".matedit .btn.pri"); await p8.waitForTimeout(150);
  await p8.click(".tabs > button:text-is('Insert')"); await p8.waitForTimeout(100);
  check("Insert has a Material button", (await p8.$$(".ribbon button:has-text('Material')")).length === 1);
  check("Insert has a Program button", (await p8.$$(".ribbon button:has-text('Program')")).length === 1);
  await p8.close();

  // 13f. Data in and fitting (0.2.7): a table read from a CSV file is inserted with its names and units; a fit
  // shows its parameters and R²; a plot draws the fitted curve and the measured points.
  const p9 = await b.newPage({ viewport: { width: 1440, height: 1000 } });
  p9.on("pageerror", e => errors.push(String(e)));
  await p9.addInitScript(([st, tin]) => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "import_table" || c === "table_text" ? tin : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, [fix.fit, fix.tabin]);
  await p9.goto(url); await p9.waitForTimeout(500); await p9.click(".bs aside .back"); await p9.waitForTimeout(500);
  const fitText = (await p9.textContent(".cpage")).replace(/[\s  ]/g, "");
  check("a fit shows its parameters with units and R²", fitText.includes("R2=0.9999") && fitText.includes("m/(m3/h)") && (await p9.$$(".cpage .katex-error")).length === 0 && (await p9.$$(".cpage .rerr")).length === 0, fitText.slice(0, 300));
  check("the plot draws the curve and the measured points", (await p9.$$(".cpage canvas")).length === 2);
  check("a differential equation shows its end values and a plot", fitText.includes("att=1s:y=") && fitText.includes("8.391mm") && (await p9.$$(".cpage .region:last-child canvas")).length === 1, fitText.slice(-200));
  await p9.click(".tabs > button:text-is('Insert')"); await p9.waitForTimeout(100);
  await p9.click(".ribbon button:has-text('From File')"); await p9.waitForTimeout(300);
  const ins = await p9.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  check("Insert › From File inserts a table with the file's names and units", ins.includes('"kind":"table"') && ins.includes('"name":"Q"') && ins.includes('"unit":"m^3/h"') && ins.includes('"text":"pump"'), ins.slice(0, 300));
  {
    // Export under a table (0.2.30): a workbook or a CSV file, by the region's id.
    const tr = await p9.$(".cpage .region.k-table .texport button");
    const id = tr && +(await tr.evaluate(el => el.closest(".region").dataset.id));
    if (tr) { await tr.click(); await p9.waitForTimeout(80); await p9.click(".menu button:has-text('Workbook (.xlsx)')"); await p9.waitForTimeout(150); }
    const ex = await p9.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "export_table").pop() ?? null));
    check("Export under a table saves it as a workbook", !!tr && ex === JSON.stringify(["export_table", { id, xlsx: true }]), ex);
  }
  await p9.close();

  // 13g. Templates and the company title block (0.2.9): File › New lists your templates; a tile starts a sheet from
  // one; Save as template asks for a name; the title block can be kept for new sheets.
  const pt = await b.newPage({ viewport: { width: 1440, height: 1000 } });
  pt.on("pageerror", e => errors.push(String(e)));
  await pt.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" || c === "new_from_template" || c === "set_options" ? st : c === "templates" ? [{ id: "pump-std", name: "Pump standard", regions: 12 }] : c === "save_template" ? null : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, fix.state);
  await pt.goto(url); await pt.waitForTimeout(500);
  await pt.click(".bs aside button:has-text('New')"); await pt.waitForTimeout(300);
  check("File › New lists your templates", (await pt.textContent(".bs")).includes("Pump standard") && (await pt.$$(".tile.tpl")).length === 1);
  await pt.click(".tile.tpl .tplopen"); await pt.waitForTimeout(300);
  const opened = await pt.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "new_from_template").pop() ?? null));
  check("a template tile starts a sheet from it", opened.includes('"id":"pump-std"'), opened);
  await pt.click("button.file"); await pt.waitForTimeout(300); await pt.click(".bs aside button:has-text('New')"); await pt.waitForTimeout(300);
  await pt.click(".tile:has-text('Save as template')"); await pt.waitForTimeout(200);
  await pt.fill(".dlg .form input", "Fan sizing"); await pt.click(".dlg button:has-text('OK')"); await pt.waitForTimeout(200);
  const saved = await pt.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "save_template").pop() ?? null));
  check("Save as template asks for a name and saves", saved.includes('"name":"Fan sizing"'), saved);
  // Replacing a template of the same name, and deleting one, ask first (review of 0.2.9). File › New is still open.
  await pt.click(".tile:has-text('Save as template')"); await pt.waitForTimeout(200);
  await pt.fill(".dlg .form input", "pump standard"); await pt.click(".dlg button:has-text('OK')"); await pt.waitForTimeout(250);
  const asked = (await pt.locator(".dlg").last().textContent().catch(() => "")) ?? "";
  const before = await pt.evaluate(() => window.__calls.filter(c => c[0] === "save_template").length);
  await pt.locator(".dlg").last().locator("button:has-text('Replace')").click(); await pt.waitForTimeout(250);
  const left = await pt.locator(".dlg").count();
  const after = await pt.evaluate(() => window.__calls.filter(c => c[0] === "save_template").length);
  check("saving over a template of the same name asks, then replaces", asked.includes("Replace the template") && after === before + 1 && left === 0, `${asked} ${left}`);
  await pt.click(".tile.tpl .tpldel"); await pt.waitForTimeout(200);
  const del0 = await pt.evaluate(() => window.__calls.filter(c => c[0] === "delete_template").length);
  const askedDel = (await pt.textContent(".dlg").catch(() => "")) ?? "";
  await pt.click(".dlg button:has-text('Delete')"); await pt.waitForTimeout(200);
  const del1 = await pt.evaluate(() => window.__calls.filter(c => c[0] === "delete_template").length);
  check("Delete asks before removing a template", del0 === 0 && askedDel.includes("Delete the template") && del1 === 1, `${del0} ${del1} ${askedDel}`);
  await pt.close();

  // 13h. Folding, hiding and export (0.2.10): a folded heading hides its section on the screen; a region hidden
  // in print is shown faint and tagged; Export › Document sends the drawn plots; Export › Web page leaves hidden regions out.
  const px = await b.newPage({ viewport: { width: 1440, height: 1000 } });
  px.on("pageerror", e => errors.push(String(e)));
  await px.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" || c === "templates" ? [] : null; } }, event: { listen: async () => () => {} } }; }, fix.ex);
  await px.goto(url); await px.waitForTimeout(500); await px.click(".bs aside .back"); await px.waitForTimeout(500);
  const exText = await px.textContent(".cpage");
  check("a folded heading hides its section on the screen", !exText.includes("fold") && exText.includes("Shown part") && exText.includes("Folded part"), exText.slice(0, 200));
  check("a region hidden in print is shown faint and tagged", (await px.$$(".cpage .region.hiddenp")).length === 1 && exText.includes("hidden in print"));
  await px.click(".cpage .region.folded .rtxt, .cpage .region.folded"); await px.keyboard.press("Escape"); await px.focus(".cpage"); await px.keyboard.press("ArrowDown"); await px.waitForTimeout(100);
  check("the arrow keys step over a folded section", (await px.textContent(".cpage .region.sel")).includes("Shown part"), await px.textContent(".cpage .region.sel"));
  await px.click("button:has-text('Format')").catch(() => {}); await px.waitForTimeout(100);
  await px.click("button:has-text('Fold Section')"); await px.waitForTimeout(100);
  const nofold = await px.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  check("Fold Section folds the selected heading", nofold.includes('"field":"fold"') && nofold.includes('"value":true'), nofold);
  await px.click(".cpage .region.folded .foldbtn"); await px.waitForTimeout(150);
  const unfold = await px.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop() ?? null));
  check("the fold arrow unfolds the section", unfold.includes('"field":"fold"') && unfold.includes('"value":false'), unfold);
  await px.click("button.file"); await px.waitForTimeout(300); await px.click(".bs aside button:has-text('Export')"); await px.waitForTimeout(300);
  await px.click(".tile:has-text('Document')"); await px.waitForTimeout(300);
  const word = await px.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "export_docx").pop() ?? null));
  check("Export › Document sends the sheet's plots as pictures, those in folded sections too", word.includes('"name":"Export.docx"') && word.split("data:image/png;base64,").length === 3, word.slice(0, 200));
  check("the folded section is folded again after the export", (await px.$$(".cpage .region canvas")).length === 1);
  await px.click(".tile:has-text('Web page')"); await px.waitForTimeout(300);
  const web = await px.evaluate(() => (window.__calls.filter(c => c[0] === "save_file").pop() ?? [null, {}])[1]);
  check("Export › Web page writes the maths as MathML and leaves hidden regions out", web.name === "Export.html" && web.data.includes("<math") && web.data.includes("Folded part") && !web.data.includes("secret") && web.data.includes("data:image/png"), (web.data ?? "").slice(0, 200));
  await px.close();

  // 14. Recovery: Discard removes the kept copy; × only closes, so the copy is offered again next time (0.1.9).
  for (const [how, sel, want] of [["Discard", ".dlg footer .btn:not(.pri)", true], ["×", ".dlg header .x", false]]) {
    const p4 = await b.newPage({ viewport: { width: 1440, height: 900 } });
    await p4.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" ? st : c === "recovery" ? { name: "Crashed sheet", saved: "30-Oct-26 10:00", path: null } : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, fix.state);
    await p4.goto(url); await p4.waitForTimeout(600);
    const asked = (await p4.textContent(".dlg"))?.includes("Crashed sheet");
    await p4.click(sel); await p4.waitForTimeout(150);
    const calls = await p4.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "recover")));
    check(`recovery: ${how} ${want ? "discards the copy" : "keeps it for next time"}`, asked && (want ? calls.includes('"keep":false') : calls === "[]"), calls);
    await p4.close();
  }

  // 15. Unsaved changes: New, a pack, Open and a recent sheet ask first; Cancel keeps the sheet, Don't save goes on (0.1.10).
  const p5 = await b.newPage({ viewport: { width: 1440, height: 900 } });
  p5.on("pageerror", e => errors.push(String(e)));
  const dirty = { ...fix.state, dirty: true };
  await p5.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" ? [{ path: "C:/calcs/old.dcalc", name: "old", modified: "29-Oct-26 09:00" }] : c === "packs" ? [{ id: "pump-power", name: "Pump power", field: "Rotating equipment", desc: "", checks: 1, regions: 9 }] : null; } }, event: { listen: async () => () => {} } }; }, dirty);
  await p5.goto(url); await p5.waitForTimeout(600);
  const replaced = () => p5.evaluate(() => window.__calls.filter(c => ["new_sheet", "new_from_pack", "open"].includes(c[0])).length);
  await p5.click(".tiles .tile:has-text('Blank Sheet')"); await p5.waitForTimeout(150);
  check("New with unsaved changes asks to save first", (await p5.textContent(".dlg"))?.includes("Save changes?") && (await replaced()) === 0);
  await p5.click(".dlg footer .btn:text-is('Cancel')"); await p5.waitForTimeout(100);
  check("Cancel keeps the sheet", (await p5.$$(".dlg")).length === 0 && (await replaced()) === 0);
  await p5.click(".bs .rcard"); await p5.waitForTimeout(150);
  await p5.click(".dlg footer .btn:text-is(\"Don't save\")"); await p5.waitForTimeout(150);
  check("a recent sheet opens after Don't save", JSON.stringify(await p5.evaluate(() => window.__calls.filter(c => c[0] === "open").pop())).includes("old.dcalc"));
  await p5.click(".bs aside button:has-text('New')"); await p5.waitForTimeout(150);
  await p5.click(".tiles.packs .tile"); await p5.waitForTimeout(150);
  check("a pack asks too", (await p5.textContent(".dlg"))?.includes("Save changes?"));
  await p5.close();

  // 15b. An edit still being worked out counts as unsaved: New right after Delete asks first (0.2.22, the calculation is off the window).
  const p5b = await b.newPage({ viewport: { width: 1440, height: 900 } });
  p5b.on("pageerror", e => errors.push(String(e)));
  await p5b.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); if (c === "apply") { await new Promise(r => setTimeout(r, 700)); return Object.assign({}, st, { dirty: true }); } return c === "state" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, fix.state);
  await p5b.goto(url); await p5b.waitForTimeout(600);
  if (await p5b.$(".bs")) { await p5b.keyboard.press("Escape"); await p5b.waitForTimeout(150); }
  await (await p5b.$$(".region"))[1].click();
  await p5b.keyboard.press("Delete"); await p5b.waitForTimeout(50);
  await p5b.keyboard.press("Control+n"); await p5b.waitForTimeout(150);
  await p5b.click(".tiles .tile:has-text('Blank Sheet')"); await p5b.waitForTimeout(1200);
  check("New right after an edit still being worked out asks to save", (await p5b.textContent(".dlg").catch(() => ""))?.includes("Save changes?") && (await p5b.evaluate(() => window.__calls.filter(c => c[0] === "new_sheet").length)) === 0);
  await p5b.close();

  // 16. A small window (0.2.23): the File bar fits its height, the ribbon folds whole groups into named buttons
  // instead of scrolling, Ctrl+F1 collapses it to the tab names, the Variables panel is kept out of the way and
  // the page shrinks to the window's width.
  const ps = await b.newPage({ viewport: { width: 600, height: 520 } });
  ps.on("pageerror", e => errors.push(e.message));
  await ps.addInitScript(f => { const m = { ...f, options: { theme: "light", units: "SI", digits: 4, paper: "A4", number: "auto" }, recent: [], version: "test" }; window.__TAURI__ = { core: { invoke: async c => c in m ? m[c] : c === "apply" || c === "new_sheet" ? JSON.parse(JSON.stringify(f.state)) : null }, event: { listen: async () => () => {} } }; }, fix);
  await ps.goto(url); await ps.waitForTimeout(500);
  const upd = await ps.$eval(".bs aside button:has-text('Updates')", el => el.getBoundingClientRect().bottom);
  check("the File bar fits a short window", upd <= 520, String(upd));
  await ps.keyboard.press("Escape"); await ps.waitForTimeout(200);
  await ps.click(".tabs button:text-is('Math')"); await ps.waitForTimeout(300);
  const rib = await ps.$eval(".ribbon", el => [el.scrollWidth, el.clientWidth]);
  check("the ribbon never scrolls sideways", rib[0] <= rib[1] + 1 && (await ps.$$(".grp[data-fit='4']")).length > 0, String(rib));
  await ps.click(".grp[data-fit='4'] .gfold >> nth=-1"); await ps.waitForTimeout(100);
  check("a folded group opens its commands, named", await ps.$eval(".grp.open .items", el => getComputedStyle(el).display !== "none" && el.textContent.includes("Factor")));
  await ps.click(".grp.open .gfold"); await ps.waitForTimeout(100);
  check("its button closes it again", (await ps.$$(".grp.open")).length === 0);
  await ps.mouse.click(300, 450);
  check("the left pane is out of the way", (await ps.$$(".lpane")).length === 0);
  const pw = await ps.$eval(".canvas", el => [el.scrollWidth, el.clientWidth]);
  check("the page fits the window's width", pw[0] <= pw[1] + 1, String(pw));
  await ps.keyboard.press("Control+F1"); await ps.waitForTimeout(100);
  check("Ctrl+F1 collapses the ribbon", await ps.$eval(".ribbon", el => getComputedStyle(el).display === "none"));
  await ps.click(".tabs button:text-is('Units')"); await ps.waitForTimeout(100);
  check("a tab shows the collapsed ribbon over the sheet", await ps.$eval(".ribbon", el => getComputedStyle(el).position === "fixed" && el.getBoundingClientRect().top >= document.querySelector(".tabs").getBoundingClientRect().bottom - 1));
  await ps.close();

  // 17. Accessibility (0.2.25): no axe violations on every page, pane, tab, dialog and menu in both themes; F6 between
  // areas; focus kept in dialogs and returned; menus by keyboard; lines read out; maths as MathML; text size; high
  // contrast and less motion.
  const axeSrc = fs.readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");
  for (const theme of ["light", "dark"]) {
    const pa = await b.newPage({ viewport: { width: 1440, height: 900 } });
    pa.on("pageerror", e => errors.push(e.message));
    await pa.addInitScript(([f, theme]) => { const m = { ...f, options: { autosave: 0, beta: false, theme, openLast: false, units: "SI", digits: 4, paper: "A4", company: "", by: "", logo: "", number: "auto", textSize: 100 }, startup_file: null, recovery: null, check_update: null, recent: [], version: "test" };
      window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => (window.__calls.push([c, a]), c in m) ? m[c] : (c === "apply" || c === "history" || c === "new_sheet" || c === "set_options") ? JSON.parse(JSON.stringify(f.state)) : null }, event: { listen: async () => () => {} } }; }, [fix, theme]);
    await pa.goto(url); await pa.waitForTimeout(600);
    const bad = [];
    const axe = async where => { if (!(await pa.evaluate(() => !!window.axe))) await pa.addScriptTag({ content: axeSrc }); const r = await pa.evaluate(() => axe.run(document, { resultTypes: ["violations"] })); for (const v of r.violations) bad.push(`${where}: ${v.id} (${v.nodes.slice(0, 2).map(n => n.target.join(" ")).join(", ")})`); };
    await axe("Home");
    for (const t of ["New", "Export", "Print", "Roadmap", "Options"]) { await pa.click(`.bs aside button:has-text('${t}')`); await pa.waitForTimeout(250); await axe(`File › ${t}`); }
    await pa.click(".bs aside .back"); await pa.waitForTimeout(300);
    await axe("sheet");
    for (const t of ["Variables", "Checks", "Symbols", "Functions", "Units", "Steps"]) { await pa.click(`.side button:has-text('${t}')`); await pa.waitForTimeout(150); await axe(`${t} pane`); }
    for (const t of ["Home", "Insert", "Math", "Engineering", "Units", "Check", "View", "Help"]) { await pa.click(`.tabs > button:text-is('${t}')`); await pa.waitForTimeout(100); await axe(`${t} tab`); }
    await pa.click(".tabs > button:text-is('Units')"); await pa.click(".ribbon .rb:has-text('Unit')"); await pa.waitForTimeout(120); await axe("a menu"); await pa.keyboard.press("Escape");
    await pa.keyboard.press("Control+k"); await pa.waitForTimeout(150); await axe("Tell me"); await pa.keyboard.press("Escape"); await pa.waitForTimeout(100);
    await pa.click(".side button:has-text('Setup')"); await pa.waitForTimeout(200); await axe("Setup dialog"); await pa.keyboard.press("Escape"); await pa.waitForTimeout(100);
    await pa.click(".ribbon .grp .help >> nth=0"); await pa.waitForTimeout(150); await axe("a help card"); await pa.keyboard.press("Escape"); await pa.waitForTimeout(100);
    const tbl = (await pa.$$(".region.k-table"))[0]; if (tbl) { await tbl.dblclick(); await pa.waitForTimeout(150); await axe("table editor"); await pa.keyboard.press("Escape"); await pa.waitForTimeout(100); }
    check(`axe finds no accessibility violations (${theme})`, bad.length === 0, bad.slice(0, 8).join(" | "));
    if (theme === "light") {
      check("maths is also given as MathML for screen readers", (await pa.$$(".cpage math")).length > 5);
      await pa.click(".region >> nth=2"); await pa.keyboard.press("ArrowDown"); await pa.waitForTimeout(150);
      const said = await pa.textContent(".sr[role=status]");
      check("a line chosen with the keyboard is read out with its result", /^Line \d+: .+/.test(said), said);
      await pa.focus(".cpage"); await pa.keyboard.press("F6"); await pa.waitForTimeout(50);
      const a1 = await pa.evaluate(() => document.activeElement.closest(".status") ? "status" : document.activeElement.className);
      await pa.keyboard.press("F6"); await pa.waitForTimeout(50);
      const a2 = await pa.evaluate(() => !!document.activeElement.closest(".top .qat"));
      await pa.keyboard.press("Shift+F6"); await pa.waitForTimeout(50);
      const a3 = await pa.evaluate(() => !!document.activeElement.closest(".status"));
      await pa.keyboard.press("Shift+F6"); await pa.keyboard.press("Shift+F6"); await pa.waitForTimeout(50);
      const a4 = await pa.evaluate(() => document.activeElement.closest(".lpane, .side")?.className ?? document.activeElement.className);
      check("F6 and Shift+F6 move between the window's areas", a1 === "status" && a2 && a3 && /lpane/.test(a4), `${a1} ${a2} ${a3} ${a4}`);
      await pa.focus(".side button:has-text('Setup')"); await pa.keyboard.press("Enter"); await pa.waitForTimeout(200);
      for (let i = 0; i < 25; i++) await pa.keyboard.press("Tab");
      const inDlg = await pa.evaluate(() => !!document.activeElement.closest(".dlg"));
      await pa.keyboard.press("Shift+Tab"); const inDlg2 = await pa.evaluate(() => !!document.activeElement.closest(".dlg"));
      await pa.keyboard.press("Escape"); await pa.waitForTimeout(100);
      check("Tab stays in a dialog and focus goes back when it closes", inDlg && inDlg2 && await pa.evaluate(() => document.activeElement.textContent.includes("Setup")));
      await pa.focus(".side button:has-text('Steps')"); await pa.keyboard.press("Control+k"); await pa.waitForTimeout(120); await pa.keyboard.press("Tab");
      const palIn = await pa.evaluate(() => !!document.activeElement.closest(".pal")); await pa.keyboard.press("Escape"); await pa.waitForTimeout(100);
      check("Tell me keeps the focus and gives it back when closed", palIn && await pa.evaluate(() => document.activeElement.textContent.includes("Steps")));
      await pa.click(".tabs > button:text-is('Units')"); await pa.focus(".ribbon .rb:has-text('Unit')"); await pa.keyboard.press("Enter"); await pa.waitForTimeout(150);
      const m1 = await pa.evaluate(() => document.activeElement.getAttribute("role"));
      await pa.keyboard.press("ArrowDown"); const m2 = await pa.evaluate(() => [...document.querySelectorAll(".menu > button")].indexOf(document.activeElement));
      await pa.keyboard.press("Escape"); await pa.waitForTimeout(80);
      check("a menu works from the keyboard: focus on its items, the arrows move, Escape goes back", /^menuitem/.test(m1) && m2 === 1 && !(await pa.$(".menu")) && await pa.evaluate(() => document.activeElement.textContent.includes("Unit")), `${m1} ${m2}`);
      await pa.click(".tabs > .file"); await pa.click(".bs aside button:has-text('Options')"); await pa.waitForTimeout(200);
      await pa.selectOption("select[aria-label='Text size']", "125"); await pa.waitForTimeout(100);
      check("Options › Text size zooms the window (the webview's zoom, not CSS zoom)", await pa.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "text_size").pop()) === '["text_size",{"n":125}]' && !document.documentElement.style.zoom));
      await pa.selectOption("select[aria-label='Text size']", "100");
      const bsF6 = []; for (let i = 0; i < 3; i++) { await pa.keyboard.press("F6"); await pa.waitForTimeout(40); bsF6.push(await pa.evaluate(() => !!document.activeElement.closest(".bs"))); }
      check("F6 on the File page stays on the File page", bsF6.every(x => x), bsF6.join());
      await pa.click(".bs aside .back"); await pa.waitForTimeout(200);
      await pa.emulateMedia({ reducedMotion: "reduce", forcedColors: "active" }); await pa.waitForTimeout(100);
      const fc = await pa.$eval(".side button.on", el => [getComputedStyle(el).outlineStyle, getComputedStyle(el).transitionDuration]).catch(e => [String(e)]);
      check("high contrast marks what is on, and motion is reduced on request", fc[0] === "solid" && fc[1].split(",").every(d => parseFloat(d) === 0), JSON.stringify(fc));
    }
    await pa.close();
  }

  check("no script errors", errors.length === 0, errors.join(" | "));
  {
    // An edit above a plot and a contour draws both again with the new values (they kept the old picture).
    const pr = await b.newPage({ viewport: { width: 1280, height: 1000 } });
    await pr.addInitScript(([a, z]) => { window.__S = a; window.__next = z; window.__TAURI__ = { core: { invoke: async c => c === "state" || c === "apply" ? JSON.parse(JSON.stringify(window.__S)) : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null }, event: { listen: async () => () => {} } }; }, fix.redraw);
    await pr.goto(url); await pr.waitForTimeout(700);
    if (await pr.$(".bs aside .back")) { await pr.click(".bs aside .back"); await pr.waitForTimeout(300); }
    const snap = () => pr.$$eval(".cpage .region canvas", cs => cs.map(c => c.toDataURL()));
    const before = await snap();
    await pr.evaluate(() => { window.__S = window.__next; });
    await pr.click(".ribbon button:has-text('US units')"); await pr.waitForTimeout(500);
    const after = await snap(), cap = await pr.textContent(".ccap");
    check("an edit above a plot and a contour draws both again", before.length === 2 && after.length === 2 && before[0] !== after[0] && before[1] !== after[1] && cap.startsWith("Least -1"), cap);
    await pr.close();
  }
  {
    // A slider: its range and unit from the engine; dragging asks for previews, letting go makes one edit.
    const ps2 = await b.newPage({ viewport: { width: 1280, height: 1000 } });
    await ps2.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" || c === "preview" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, fix.slider);
    await ps2.goto(url); await ps2.waitForTimeout(700);
    if (await ps2.$(".bs aside .back")) { await ps2.click(".bs aside .back"); await ps2.waitForTimeout(300); }
    const rg = await ps2.$(".cpage .region[data-id='1'] .slider input[type=range]");
    const attrs = rg && await rg.evaluate(el => [el.min, el.max, el.step, el.value, el.getAttribute("aria-label")]);
    const txt = await ps2.textContent(".cpage .region[data-id='1'] .slider");
    await ps2.evaluate(() => { window.__calls = []; });
    await rg.evaluate(el => { for (const v of [125, 130, 135]) { el.value = String(v); el.dispatchEvent(new Event("input", { bubbles: true })); } el.dispatchEvent(new Event("change", { bubbles: true })); });
    await ps2.waitForTimeout(300);
    const calls = await ps2.evaluate(() => window.__calls.filter(c => c[0] === "preview" || c[0] === "apply").map(c => [c[0], c[1].op.Slide?.value]));
    const previews = calls.filter(c => c[0] === "preview"), applies = calls.filter(c => c[0] === "apply");
    check("a slider shows its range in the line's unit; dragging previews, letting go makes one edit", JSON.stringify(attrs) === JSON.stringify(["50", "150", "5", "120", "Q in m³/h"]) && txt.includes("150 m³/h") && previews.length >= 1 && previews.length <= 3 && applies.length === 1 && applies[0][1] === 135, JSON.stringify([attrs, txt, calls]));
    await ps2.close();
  }
  {
    // Preferred units (0.2.32): one row per kind (base SI units among the choices, g for standard gravity), sent
    // to the engine as the sheet's setting.
    const pp = await b.newPage({ viewport: { width: 1280, height: 1000 } });
    await pp.addInitScript(([st, lists]) => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "lists" ? lists : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, [fix.state, fix.lists]);
    await pp.goto(url); await pp.waitForTimeout(700);
    if (await pp.$(".bs aside .back")) { await pp.click(".bs aside .back"); await pp.waitForTimeout(300); }
    await pp.click(".tabs > button:text-is('Units')"); await pp.waitForTimeout(100);
    await pp.click(".ribbon button:has-text('Preferred Units')"); await pp.waitForTimeout(250);
    const rows = await pp.$$eval(".form.prefer label", ls => ls.map(l => l.textContent));
    const sel = l => `.form.prefer label:text-is('${l}') + select`;
    const accel = await pp.$$eval(`${sel("Acceleration")} option`, os => os.map(o => o.textContent));
    const temps = await pp.$$eval(`${sel("Temperature")} option`, os => os.map(o => o.value));
    await pp.selectOption(sel("Pressure"), "bar"); await pp.selectOption(sel("Acceleration"), "gn");
    await pp.evaluate(() => { window.__calls = []; });
    await pp.click(".dlg .btn.pri"); await pp.waitForTimeout(150);
    const sent = await pp.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op ?? null));
    check("Preferred units lists each kind and sends the choices as the sheet's setting", rows.includes("Pressure") && rows.some(r => r.startsWith("Electric (")) && JSON.stringify(accel) === JSON.stringify(["Automatic", "m/s²", "g (standard gravity)"]) && temps.includes("°C") && !temps.some(t => ["degC", "Δ°C", "deltaF"].includes(t)) && sent === JSON.stringify({ SheetSet: { field: "prefer", value: ["bar", "gn"] } }), JSON.stringify([rows.slice(0, 6), accel, temps, sent]));
    await pp.close();
  }
  {
    // A locked region (0.2.31): marked, not opened for editing, its slider disabled; the menu offers Unlock; Lock All
    // locks the rest in one step.
    const st = JSON.parse(JSON.stringify(fix.slider)); st.sheet.regions[0].lock = true;
    const pl = await b.newPage({ viewport: { width: 1280, height: 1000 } });
    await pl.addInitScript(st => { window.__calls = []; window.__TAURI__ = { core: { invoke: async (c, a) => { window.__calls.push([c, a]); return c === "state" || c === "apply" ? st : c === "options" ? { theme: "light", autosave: 0, units: "SI", digits: 4, paper: "A4", number: "auto" } : c === "recent" || c === "packs" ? [] : null; } }, event: { listen: async () => () => {} } }; }, st);
    await pl.goto(url); await pl.waitForTimeout(700);
    if (await pl.$(".bs aside .back")) { await pl.click(".bs aside .back"); await pl.waitForTimeout(300); }
    const r1 = ".cpage .region[data-id='1']";
    const marked = !!(await pl.$(`${r1}.locked .lockmark`)) && await pl.$eval(`${r1} input[type=range]`, el => el.disabled);
    // On the region itself: where the middle of a line falls (the result, the unit button) depends on the fonts.
    await pl.$eval(r1, el => el.dispatchEvent(new MouseEvent("dblclick", { bubbles: true })));
    // The message may take a moment on a slow machine: wait for it rather than for a fixed time.
    const said = await pl.waitForFunction(() => document.body.textContent.includes("is locked"), null, { timeout: 3000 }).then(() => "is locked", () => "");
    const editing = !!(await pl.$(`${r1}.editing`));
    await pl.$eval(r1, el => el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 300, clientY: 300 }))); await pl.waitForTimeout(80);
    const menu = await pl.$$eval(".menu button", bs => bs.map(b => b.textContent));
    await pl.keyboard.press("Escape");
    await pl.click(".tabs > button:text-is('Check')"); await pl.waitForTimeout(100);
    await pl.evaluate(() => { window.__calls = []; });
    await pl.click(".ribbon button:has-text('Lock All')"); await pl.waitForTimeout(150);
    const batch = await pl.evaluate(() => JSON.stringify(window.__calls.filter(c => c[0] === "apply").pop()?.[1]?.op ?? null));
    check("a locked region is marked, not opened for editing, offers Unlock; Lock All locks the rest", marked && !editing && said.includes("is locked") && menu.some(m => m.includes("Unlock")) && batch === JSON.stringify({ Set: { id: 2, field: "lock", value: true } }), JSON.stringify([marked, editing, said, menu, batch]));
    await pl.close();
  }
  await b.close(); srv.close();
  console.log(failed ? `${failed} failed` : "all passed");
  process.exit(failed ? 1 : 0);
})();
