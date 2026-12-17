// Small building blocks: icons, menus, dialogs, tabs and form rows.
import { For, Show, JSX, createSignal, onMount, onCleanup } from "solid-js";
import { menu, setMenu, Item, closeDialog, msg, setMsg } from "./store";
import { Help } from "./help";

export const Icon = (p: { n: string; size?: number }) => (
  <svg style={p.size ? { width: `${p.size}px`, height: `${p.size}px` } : undefined}><use href={`#i-${p.n}`} /></svg>
);

export const Menu = () => {
  // Open submenus by depth: hovering an item at depth d replaces everything deeper.
  const [subs, setSubs] = createSignal<{ x: number; y: number; px: number; items: Item[] }[]>([]);
  // The keyboard: focus goes to the first item; the arrow keys move, → opens a submenu and ← leaves it; Escape closes
  // the menu and focus goes back to where it was.
  let back: HTMLElement | null = null, kbd = false;
  const openers: HTMLElement[] = [];
  const close = () => { setMenu(null); setSubs([]); };
  const enabled = (el: Element) => [...el.querySelectorAll<HTMLButtonElement>(":scope > button:not([disabled])")];
  const nav = (e: KeyboardEvent, el: HTMLElement, depth: number) => {
    const bs = enabled(el), i = bs.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); bs[(i + (e.key === "ArrowDown" ? 1 : -1) + bs.length) % bs.length]?.focus(); }
    else if (e.key === "Home" || e.key === "End") { e.preventDefault(); bs[e.key === "Home" ? 0 : bs.length - 1]?.focus(); }
    else if (e.key === "ArrowRight" && bs[i]?.getAttribute("aria-haspopup")) { e.preventDefault(); kbd = true; openers[depth] = bs[i]; bs[i].dispatchEvent(new MouseEvent("mouseenter")); }
    else if (e.key === "ArrowLeft" && depth > 0) { e.preventDefault(); setSubs(subs().slice(0, depth - 1)); openers[depth - 1]?.focus(); }
    else if (e.key === "Tab") { e.preventDefault(); close(); back?.focus(); }
  };
  const list = (items: Item[], x: number, y: number, depth: number, px = 0): JSX.Element => {
    let el!: HTMLDivElement;
    onMount(() => {
      if (depth === 0) back = document.activeElement as HTMLElement | null;
      if (depth === 0 || kbd) { kbd = false; enabled(el)[0]?.focus({ preventScroll: true }); }
      const r = el.getBoundingClientRect();
      if (r.bottom > innerHeight - 4) el.style.top = `${Math.max(4, innerHeight - r.height - 4)}px`;
      if (r.right > innerWidth - 4) el.style.left = `${Math.max(4, depth ? px - r.width : innerWidth - r.width - 4)}px`;
    });
    return (
      <div class="menu" ref={el} role="menu" style={{ left: `${x}px`, top: `${y}px` }} onKeyDown={e => nav(e, el, depth)} onMouseDown={e => e.stopPropagation()} onContextMenu={e => e.preventDefault()}>
        <For each={items}>{it => it === "-" ? <hr role="separator" /> : (
          <button disabled={it.off} classList={{ on: it.on }} role={it.on !== undefined ? "menuitemcheckbox" : "menuitem"} aria-checked={it.on !== undefined ? !!it.on : undefined} aria-haspopup={it.sub ? "menu" : undefined}
            onMouseEnter={e => { const r = e.currentTarget.getBoundingClientRect(); setSubs([...subs().slice(0, depth), ...(it.sub ? [{ x: r.right, y: r.top - 4, px: r.left, items: it.sub }] : [])]); }}
            onClick={() => { if (it.sub) return; close(); if (back?.isConnected) back.focus(); it.run?.(); }}>
            <i class="tick">{it.on ? "✓" : it.icon ? <Icon n={it.icon} /> : ""}</i><span>{it.label}</span>{it.keys && <kbd>{it.keys}</kbd>}{it.sub && <b class="more">›</b>}
          </button>
        )}</For>
      </div>
    );
  };
  const down = (e: MouseEvent) => { if (!(e.target as HTMLElement).closest?.(".menu")) close(); };
  const key = (e: KeyboardEvent) => { if (e.key === "Escape" && menu()) { e.stopPropagation(); e.preventDefault(); if (subs().length && document.activeElement?.closest(".menu") !== document.querySelector(".menu")) { const d = subs().length; setSubs(subs().slice(0, -1)); openers[d - 1]?.focus(); return; } close(); back?.focus(); } };
  onMount(() => { document.addEventListener("mousedown", down); document.addEventListener("keydown", key, true); });
  onCleanup(() => { document.removeEventListener("mousedown", down); document.removeEventListener("keydown", key, true); });
  return (
    <Show when={menu()}>{m => <>{list(m().items, m().x, m().y, 0)}<For each={subs()}>{(s, i) => list(s.items, s.x, s.y, i() + 1, s.px)}</For></>}</Show>
  );
};

export const Toast = () => (
  <Show when={msg()}>{m => <div id="toast" classList={{ ok: m().ok }} onClick={() => setMsg(null)}>{m().text}</div>}</Show>
);

let dlgN = 0;
/** Gives each form control the name of the label written before it (a label beside its control, not around it). */
export const nameControls = (el: HTMLElement) => {
  for (const l of el.querySelectorAll<HTMLLabelElement>("label")) {
    if (l.control) continue;
    const n = l.nextElementSibling, c = n?.matches("input, select, textarea") ? n : n?.querySelector("input, select, textarea");
    if (c && !c.getAttribute("aria-label")) c.setAttribute("aria-label", l.textContent?.trim() ?? "");
  }
};
/** A modal dialog. `ok` returns false to keep it open. */
export const Dialog = (p: { title: string; wide?: boolean; children: JSX.Element; ok?: () => boolean | void | Promise<boolean | void>; okText?: string; extra?: JSX.Element; cancel?: string; help?: string; no?: () => void }) => {
  const done = async () => { if (!p.ok || (await p.ok()) !== false) closeDialog(); };
  const key = (e: KeyboardEvent) => {
    if (e.key === "Escape") { e.stopPropagation(); closeDialog(); }
    if (e.key === "Enter" && !(e.target instanceof HTMLTextAreaElement) && !(e.target instanceof HTMLButtonElement)) { e.preventDefault(); done(); }
  };
  let el!: HTMLDivElement;
  // Focus goes into the dialog, stays there with Tab and Shift+Tab, and goes back where it was when the dialog closes.
  const back = document.activeElement as HTMLElement | null, id = `dlg${++dlgN}`;
  const mo = new MutationObserver(() => nameControls(el));
  onMount(() => { nameControls(el); mo.observe(el, { childList: true, subtree: true }); });
  onMount(() => ((el.querySelector("input:not([type=checkbox]),textarea") ?? el.querySelector(".btn.pri") ?? el.querySelector("footer .btn")) as HTMLElement | null)?.focus());
  onCleanup(() => { mo.disconnect(); if (back?.isConnected) back.focus(); });
  const trap = (e: KeyboardEvent) => {
    if (e.key !== "Tab") return;
    const fs = [...el.querySelectorAll<HTMLElement>("button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea, a[href], [tabindex='0']")].filter(x => x.offsetParent);
    if (!fs.length) return;
    const [a, z] = [fs[0], fs[fs.length - 1]];
    if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); } else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); }
  };
  return (
    <div class="ov" onKeyDown={e => { trap(e); key(e); }}>
      <section class="dlg" classList={{ wide: p.wide }} ref={el} role="dialog" aria-modal="true" aria-labelledby={id}>
        <header role="none"><h2 class="dtitle" id={id}>{p.title}</h2>{p.help && <Help k={p.help} />}<button class="x" aria-label="Close" onClick={closeDialog}>×</button></header>
        <div class="bd">{p.children}</div>
        <footer role="none">{p.extra}<span class="grow" />{p.ok && <button class="btn pri" onClick={done}>{p.okText ?? "OK"}</button>}<button class="btn" onClick={() => { p.no?.(); closeDialog(); }}>{p.cancel ?? (p.ok ? "Cancel" : "Close")}</button></footer>
      </section>
    </div>
  );
};

export const Tabs = (p: { tabs: [string, string][]; on: string; set: (k: string) => void }) => (
  <div class="dtabs"><For each={p.tabs}>{([k, l]) => <button classList={{ on: p.on === k }} aria-current={p.on === k ? "true" : undefined} onClick={() => p.set(k)}>{l}</button>}</For></div>
);

export const Row = (p: { label: string; children: JSX.Element }) => <><label>{p.label}</label><div>{p.children}</div></>;
export const Text = (p: { value: string | number | null | undefined; set: (v: string) => void; type?: string; disabled?: boolean; placeholder?: string; list?: string }) => (
  <input type={p.type ?? "text"} value={p.value ?? ""} disabled={p.disabled} placeholder={p.placeholder} list={p.list} onChange={e => p.set(e.currentTarget.value)} />
);
export const Pick = (p: { value: string; set: (v: string) => void; options: (string | [string, string])[]; disabled?: boolean; label?: string }) => (
  <select value={p.value} disabled={p.disabled} aria-label={p.label} onChange={e => p.set(e.currentTarget.value)}>
    <For each={p.options}>{o => typeof o === "string" ? <option value={o}>{o}</option> : <option value={o[0]}>{o[1]}</option>}</For>
  </select>
);
export const Check = (p: { label: string; value: boolean; set: (v: boolean) => void; disabled?: boolean }) => (
  <label class="chk"><input type="checkbox" checked={p.value} disabled={p.disabled} onChange={e => p.set(e.currentTarget.checked)} />{p.label}</label>
);
export const Seg = (p: { options: [string, string][]; value: string; set: (v: string) => void }) => (
  <div class="seg" role="group"><For each={p.options}>{([k, l]) => <button classList={{ on: p.value === k }} aria-pressed={p.value === k} onClick={() => p.set(k)}>{l}</button>}</For></div>
);
