// The converter tab: first "choose the file", then the dashboard of formats. A format
// that this file cannot become carries a ✕ and says why when the pointer is on it;
// the others convert — the file's chip turns into the new format and the result lands
// in Downloads → DeX → Çevrilmiş. Teachers and normal users only; pupils have no tab.

import { h, svg, clear } from "./dom";
import { ICONS } from "./icons";
import { IS_TAURI } from "../core/bridge";
import { State } from "../core/state";
import { Native, type ConvOpt } from "../dex/native";
import type { ViewActions, ViewHost } from "./views";

// ── What is being converted ───────────────────────────────────────────────────

export const Convert = {
  file: null as File | null,
  /** Set when the file is already on this PC (dropped, or taken from the chat). */
  path: null as string | null,
  name: "",
  ext: "",
  options: [] as ConvOpt[],
  busy: false,
  target: "",
  result: null as { name: string; path: string; bytes: number } | null,
  note: "",
  version: 0,

  get has(): boolean {
    return !!(this.file || this.path);
  },

  async setFile(f: File) {
    this.file = f;
    this.path = null;
    await this.start(f.name);
  },

  async setPath(name: string, path: string) {
    this.file = null;
    this.path = path;
    await this.start(name);
  },

  async start(name: string) {
    this.name = name;
    this.ext = (name.includes(".") ? name.split(".").pop()! : "").toLowerCase();
    this.target = "";
    this.result = null;
    this.note = "";
    this.options = await optionsFor(this.ext);
    this.version++;
    State.notify();
  },

  clear() {
    this.file = null;
    this.path = null;
    this.name = "";
    this.ext = "";
    this.options = [];
    this.target = "";
    this.result = null;
    this.note = "";
    this.busy = false;
    this.version++;
  },
};

/** In a plain browser (development) there is no Rust side: a plausible table stands in. */
async function optionsFor(ext: string): Promise<ConvOpt[]> {
  if (IS_TAURI) return (await Native.convertOptions(ext)) ?? [];
  const all = CARDS.flatMap((c) => c.chips);
  const cat = (e: string) => CARDS.find((c) => c.chips.includes(e))?.id ?? "";
  return all.map((t) => {
    const same = t === ext;
    const ok = !same && cat(t) === cat(ext) && cat(ext) !== "other";
    const reason = same ? `Fayl artıq ${ext.toUpperCase()} formatındadır`
      : cat(ext) === "other" ? `${ext.toUpperCase()} proqram və ya disk faylıdır, başqa formata çevrilmir`
      : cat(t) === "other" ? `${ext.toUpperCase()} faylından ${t.toUpperCase()} düzəltmək olmur`
      : `${ext.toUpperCase()} ilə ${t.toUpperCase()} arasında çevirmə mümkün deyil`;
    return { target: t, label: t.toUpperCase(), available: ok || (cat(ext) === "docs" && ["xlsx", "pptx"].includes(t)), reason: ok ? "" : reason };
  });
}

// ── The cards (as in the design) ──────────────────────────────────────────────

interface Card { id: string; title: string; sub: string; icon: string; chips: string[] }

const CARDS: Card[] = [
  { id: "docs", title: "Sənədlər", sub: "Mətn və ofis faylları", icon: "doc", chips: ["docx", "doc", "pdf", "txt", "rtf", "odt", "pptx", "ppt", "odp", "ppsx", "html", "htm", "epub"] },
  { id: "sheets", title: "Cədvəllər", sub: "Excel və oxşar faylları", icon: "sheet", chips: ["xlsx", "xls", "csv", "ods"] },
  { id: "images", title: "Şəkillər", sub: "Rəsm və foto faylları", icon: "image", chips: ["jpg", "jpeg", "png", "gif", "tif", "tiff", "bmp", "svg"] },
  { id: "media", title: "Audio / Video", sub: "Səs və video faylları", icon: "media", chips: ["mp3", "wav", "mp4", "mov", "avi"] },
  { id: "archives", title: "Arxiv", sub: "Sıxılmış fayllar", icon: "archive", chips: ["zip", "rar", "7z", "tar"] },
  { id: "other", title: "Digər", sub: "Tətbiq və xüsusi fayllar", icon: "other", chips: ["exe", "iso", "dmg", "apk"] },
];

const CHIP_CLASS: Record<string, string> = {
  docx: "c-blue", doc: "c-blue", pdf: "c-red", txt: "c-slate", rtf: "c-slate", odt: "c-slate",
  pptx: "c-orange", ppt: "c-orange", odp: "c-orange", ppsx: "c-orange", html: "c-teal", htm: "c-teal", epub: "c-teal",
  xlsx: "c-green", xls: "c-green", csv: "c-green", ods: "c-green",
  jpg: "c-violet", jpeg: "c-violet", png: "c-violet", gif: "c-violet", tif: "c-violet", tiff: "c-violet", bmp: "c-violet", svg: "c-violet",
  mp3: "c-pink", wav: "c-pink", mp4: "c-sky", mov: "c-sky", avi: "c-slate",
  zip: "c-amber", rar: "c-amber", "7z": "c-amber", tar: "c-amber",
  exe: "c-indigo", iso: "c-indigo", dmg: "c-indigo", apk: "c-indigo",
};

const chipClass = (ext: string) => CHIP_CLASS[ext] ?? "c-slate";

// ── Step 1: choose the file ───────────────────────────────────────────────────

export function buildConvertPick(actions: ViewActions): ViewHost {
  const input = h("input", { type: "file", style: "display:none" }) as HTMLInputElement;
  input.addEventListener("change", async () => {
    const f = input.files?.[0];
    input.value = "";
    if (!f) return;
    await Convert.setFile(f);
    actions.setView("convertDash");
  });
  const choose = () => input.click();
  const tile = h("div", { class: "cv-tile" }, h("img", { src: "/dex/cv-tile.png", alt: "", draggable: "false" }));
  const btn = h("button", { class: "cv-btn", onclick: (e: Event) => { e.stopPropagation(); choose(); } }, svg(ICONS.file, 15), h("span", { text: "Faylı seç" }));
  const panel = h(
    "div",
    { class: "card cv-pick", onclick: choose },
    tile,
    h("div", { class: "cv-text" }, h("div", { class: "cv-title", text: "Çevirmək istədiyiniz faylı seçin" }), h("div", { class: "cv-sub", text: "TXT-dən Excel-ə və digər formatlara çevirin" }), btn),
    input,
  );
  const el = h("div", { class: "view" }, panel);
  return { el, sync() { /* nothing to refresh */ } };
}

// ── Step 2: the dashboard of formats ──────────────────────────────────────────

export function buildConvertDash(actions: ViewActions): ViewHost {
  const srcChip = h("div", { class: "fchip src" });
  const dstChip = h("div", { class: "fchip dst" });
  const arrow = h("div", { class: "farrow" }, svg(ICONS.arrow, 18, { stroke: 2 }));
  const fname = h("div", { class: "cv-fname" });
  const flow = h("div", { class: "cv-flow" }, srcChip, arrow, dstChip);
  const again = h("button", { class: "cv-mini", text: "Başqa fayl", onclick: () => { Convert.clear(); actions.setView("convert"); } });
  const top = h("div", { class: "cv-top" }, h("div", { class: "cv-file" }, svg(ICONS.file, 16), fname), flow, again);
  const grid = h("div", { class: "cv-grid" });
  const hint = h("div", { class: "cv-hint" });
  const done = h("div", { class: "cv-done" });
  const el = h("div", { class: "view" }, h("div", { class: "card cv-card" }, top, done, h("div", { class: "cv-scroll" }, grid), hint));

  let built = -1;
  const setHint = (text: string, kind: "" | "warn" | "ok" = "") => {
    hint.textContent = text;
    hint.className = `cv-hint ${kind}`;
  };
  const idle = () => setHint(Convert.note || (Convert.result ? `Hazırdır: ${Convert.result.name}` : "Çevirmək istədiyin formata bas. ✕ olanlar bu fayl üçün mümkün deyil — üstünə gələndə səbəbi yazılır."), Convert.result ? "ok" : "");

  function chip(ext: string): HTMLElement {
    const opt = Convert.options.find((o) => o.target === ext);
    const same = ext === Convert.ext;
    const ok = !!opt?.available;
    const c = h("button", { class: `fmt ${chipClass(ext)}${ok ? "" : " off"}${same ? " srcfmt" : ""}${Convert.target === ext ? " working" : ""}`, text: ext.toUpperCase() });
    c.addEventListener("pointerenter", () => {
      if (Convert.busy) return;
      if (ok) setHint(`${Convert.ext.toUpperCase()} → ${ext.toUpperCase()}: bas və çevir`);
      else setHint(opt?.reason || "Bu çevirmə mümkün deyil", "warn");
    });
    c.addEventListener("pointerleave", () => !Convert.busy && idle());
    c.addEventListener("click", () => {
      if (Convert.busy) return;
      if (!ok) {
        c.classList.remove("shake");
        void c.offsetWidth;
        c.classList.add("shake");
        setHint(opt?.reason || "Bu çevirmə mümkün deyil", "warn");
        return;
      }
      void run(ext, c);
    });
    return c;
  }

  async function run(ext: string, chipEl: HTMLElement) {
    Convert.busy = true;
    Convert.target = ext;
    Convert.result = null;
    Convert.note = "";
    el.classList.add("converting");
    chipEl.classList.add("working");
    dstChip.textContent = ext.toUpperCase();
    dstChip.className = `fchip dst show ${chipClass(ext)}`;
    setHint(`${Convert.ext.toUpperCase()} → ${ext.toUpperCase()} çevrilir…`);
    const started = performance.now();
    const res = Convert.path ? await Native.convertPath(Convert.path, ext) : Convert.file ? await Native.convert(Convert.file, ext) : { ok: false as const, reason: "Fayl seçilməyib" };
    // let the animation be seen even for a small file
    const rest = 900 - (performance.now() - started);
    if (rest > 0) await new Promise((r) => setTimeout(r, rest));
    Convert.busy = false;
    el.classList.remove("converting");
    if (res.ok) {
      Convert.result = res.file;
      // the file's chip turns into the new format
      srcChip.classList.remove("flip");
      void srcChip.offsetWidth;
      srcChip.classList.add("flip");
      window.setTimeout(() => {
        srcChip.textContent = ext.toUpperCase();
        srcChip.className = `fchip src flip ${chipClass(ext)}`;
      }, 260);
      dstChip.className = "fchip dst";
      arrow.classList.add("ok");
      setHint(`Hazırdır: ${res.file.name}`, "ok");
      renderDone();
    } else {
      Convert.note = res.reason.replace(/^Çevirmə alınmadı:\s*/, "");
      Convert.target = "";
      dstChip.className = "fchip dst";
      setHint(Convert.note || "Bu fayl çevrilmədi", "warn");
    }
    built = -1;
    render();
  }

  function renderDone() {
    clear(done);
    if (!Convert.result) return;
    const r = Convert.result;
    done.append(
      h("div", { class: "cv-okmark" }, svg(ICONS.check, 14, { stroke: 3 })),
      h("span", { class: "cv-rname", text: r.name }),
      h("button", { class: "cv-mini primary", text: "Qovluqda göstər", onclick: () => void Native.reveal(r.path) }),
      h("button", { class: "cv-mini", text: "Başqa format", onclick: () => {
        Convert.result = null;
        Convert.target = "";
        clear(done);
        arrow.classList.remove("ok");
        srcChip.className = `fchip src ${chipClass(Convert.ext)}`;
        srcChip.textContent = Convert.ext.toUpperCase();
        idle();
      } }),
    );
  }

  function render() {
    fname.textContent = Convert.name || "fayl";
    if (!Convert.result) {
      srcChip.className = `fchip src ${chipClass(Convert.ext)}`;
      srcChip.textContent = (Convert.ext || "?").toUpperCase();
      dstChip.className = "fchip dst";
      arrow.classList.remove("ok");
      clear(done);
    }
    clear(grid);
    for (const card of CARDS) {
      const c = h(
        "div",
        { class: `cv-cat cat-${card.id}` },
        h("img", { class: "cat-hat", src: "/dex/cat-hat.png", alt: "", draggable: "false" }),
        h("div", { class: "cat-head" }, h("img", { class: "cat-icon", src: `/dex/cat-${card.icon}.png`, alt: "", draggable: "false" }), h("div", {}, h("div", { class: "cat-title", text: card.title }), h("div", { class: "cat-sub", text: card.sub }))),
        h("div", { class: "cat-chips" }, ...card.chips.map(chip)),
      );
      grid.append(c);
    }
    idle();
  }

  return {
    el,
    sync() {
      if (built === Convert.version) return;
      built = Convert.version;
      render();
    },
  };
}
