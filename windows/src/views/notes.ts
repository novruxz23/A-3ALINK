// Qeydlər — DeX's notes pad and the shelf of files. It takes the place the AI chat
// used to have: nothing is sent anywhere, everything stays on this PC.
//
//  * Qeydlər: written notes, texts picked with the mouse button, and (if switched
//    on) texts copied anywhere.
//  * Fayllar: every file that was dropped on DeX, pasted here, or copied in Explorer
//    (Ctrl+C) while the watcher is on. The file is kept on the shelf; from here it can
//    be copied back to the clipboard, opened, converted or deleted.

import { h, svg, clear } from "./dom";
import { ICONS } from "./icons";
import { Bridge } from "../core/bridge";
import { Native } from "../dex/native";
import { Convert } from "./convert";
import { Sound } from "../core/sound";
import { State } from "../core/state";
import {
  addFileNote, addTextNote, deleteNote, editNote, fmtBytes, fmtTime, setPrefs, sortedNotes, store, togglePin,
  type Note,
} from "../dex/store";
import type { ViewActions, ViewHost } from "./views";

type Tab = "text" | "file";

/** Copies text even when the page does not hold the keyboard focus (the island never steals it for long). */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const box = document.createElement("textarea");
    box.value = text;
    box.style.cssText = "position:fixed;left:-9999px;top:0;opacity:0";
    document.body.append(box);
    box.select();
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {
      ok = false;
    }
    box.remove();
    return ok;
  }
}

function readBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Faylı oxumaq alınmadı."));
    reader.onload = () => {
      const url = String(reader.result);
      resolve(url.slice(url.indexOf(",") + 1));
    };
    reader.readAsDataURL(file);
  });
}

/** A small round button with a hover title. */
function iconBtn(path: string, title: string, onClick: (e: MouseEvent) => void, size = 13): HTMLButtonElement {
  const b = h("button", { class: "nt-btn", title }, svg(path, size, { stroke: 1.8 })) as HTMLButtonElement;
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    onClick(e);
  });
  return b;
}

/** A text button (for the file rows, where a word says more than a symbol). */
function wordBtn(label: string, title: string, onClick: (b: HTMLButtonElement) => void): HTMLButtonElement {
  const b = h("button", { class: "nt-word", title, text: label }) as HTMLButtonElement;
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    onClick(b);
  });
  return b;
}

function tell(b: HTMLElement, text: string, ms = 1300) {
  const before = b.textContent ?? "";
  const keepIcon = b.querySelector("svg");
  b.classList.add("done");
  if (!keepIcon) b.textContent = text;
  window.setTimeout(() => {
    b.classList.remove("done");
    if (!keepIcon) b.textContent = before;
  }, ms);
}

export function buildNotes(actions: ViewActions): ViewHost {
  let tab: Tab = "text";
  let query = "";
  let editing = "";
  let key = "";
  let flashTimer = 0;

  const tabText = h("button", { class: "nt-tab on" });
  const tabFile = h("button", { class: "nt-tab" });
  const search = h("input", { type: "text", class: "nt-search", placeholder: "Axtar…", spellcheck: "false" }) as HTMLInputElement;
  const watchChip = h("button", { class: "nt-chip" });
  const top = h("div", { class: "nt-top" }, tabText, tabFile, h("div", { class: "grow" }), watchChip, search);

  const list = h("div", { class: "nt-list chat-log" });
  const flash = h("div", { class: "nt-flash" });

  const input = h("textarea", {
    class: "chat-input nt-input",
    rows: "1",
    placeholder: "Qeyd yaz… (Enter — əlavə et, Shift+Enter — yeni sətir)",
    spellcheck: "false",
  }) as HTMLTextAreaElement;
  const add = h("button", { class: "send-btn", title: "Qeyd əlavə et" }, svg(ICONS.check, 12, { stroke: 2.4 }));
  const fileInput = h("input", { type: "file", multiple: "true", style: "display:none" }) as HTMLInputElement;
  const attach = h("button", { class: "model-btn nt-attach", title: "Fayl əlavə et" }, svg(ICONS.file, 13), h("span", { text: "Fayl" }));
  const textBar = h("div", { class: "chat-bar nt-bar" }, input, attach, add);
  const fileBar = h(
    "div",
    { class: "chat-bar nt-bar nt-filebar" },
    h("span", { class: "nt-hint", text: "Faylı bura at, yapışdır (Ctrl+V) və ya Explorer-də kopyala." }),
    h("div", { class: "grow" }),
  );
  const attach2 = h("button", { class: "model-btn nt-attach", title: "Fayl əlavə et" }, svg(ICONS.file, 13), h("span", { text: "Fayl seç" }));
  fileBar.append(attach2, fileInput);

  const card = h("div", { class: "card wash chat-card" }, h("div", { class: "chat-body nt-body" }, top, list, flash, textBar, fileBar));
  card.style.setProperty("--wash", "rgba(56,189,248,0.4)");
  const el = h("div", { class: "view" }, card);

  function say(text: string) {
    flash.textContent = text;
    window.clearTimeout(flashTimer);
    flashTimer = window.setTimeout(() => (flash.textContent = ""), 2800);
  }

  function setTab(t: Tab) {
    if (tab === t) return;
    tab = t;
    editing = "";
    key = "";
    Sound.play("blip");
    State.notify();
  }

  tabText.addEventListener("click", () => setTab("text"));
  tabFile.addEventListener("click", () => setTab("file"));
  search.addEventListener("input", () => {
    query = search.value.trim().toLowerCase();
    key = "";
    State.notify();
  });
  search.addEventListener("keydown", (e) => e.stopPropagation());
  watchChip.addEventListener("click", () => {
    if (tab === "text") setPrefs({ copyText: !store.prefs.copyText });
    else setPrefs({ copyFiles: !store.prefs.copyFiles });
    Sound.play("blip");
    State.notify();
  });

  // ── Adding ────────────────────────────────────────────────────────────────

  function grow() {
    input.style.height = "auto";
    input.style.height = `${Math.min(64, input.scrollHeight)}px`;
  }

  function submit() {
    const note = addTextNote(input.value, "yazıldı");
    if (!note) return;
    input.value = "";
    grow();
    Sound.play("send");
    list.scrollTop = 0;
  }

  async function addFiles(files: File[]) {
    let added = 0;
    for (const f of files) {
      try {
        if (f.size > 40_000_000) throw new Error(`${f.name || "Fayl"} çox böyükdür (limit 40 MB).`);
        const r = await Bridge.ingestBytes(f.name || `fayl-${Date.now()}`, await readBase64(f));
        addFileNote(r, "atıldı");
        added++;
      } catch (err) {
        say(String(err).replace(/^Error:\s*/, ""));
        Sound.play("error");
      }
    }
    if (added) {
      Sound.play("approve");
      say(added === 1 ? "Fayl rafa qoyuldu." : `${added} fayl rafa qoyuldu.`);
      tab = "file";
      key = "";
      State.notify();
    }
  }

  add.addEventListener("click", submit);
  input.addEventListener("input", grow);
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      submit();
    }
    e.stopPropagation(); // Escape closes the island, not the field
  });
  input.addEventListener("paste", (e) => {
    const files = Array.from(e.clipboardData?.files ?? []);
    if (files.length) {
      e.preventDefault();
      void addFiles(files);
    }
  });
  // Ctrl+V anywhere in the notes, with the field not focused, pastes files too
  window.addEventListener("paste", (e) => {
    if (State.view !== "notes" || e.target === input) return;
    const files = Array.from(e.clipboardData?.files ?? []);
    if (files.length) {
      e.preventDefault();
      void addFiles(files);
    }
  });
  for (const b of [attach, attach2]) b.addEventListener("click", () => fileInput.click());
  fileInput.addEventListener("change", () => {
    const files = Array.from(fileInput.files ?? []);
    fileInput.value = "";
    if (files.length) void addFiles(files);
  });

  // ── Rows ──────────────────────────────────────────────────────────────────

  function meta(n: Note): HTMLElement {
    const parts = [fmtTime(n.at), n.source];
    if (n.file) parts.unshift(fmtBytes(n.file.size));
    return h("div", { class: "nt-meta", text: parts.join(" · ") });
  }

  function textRow(n: Note): HTMLElement {
    if (editing === n.id) {
      const box = h("textarea", { class: "nt-edit", rows: "3", spellcheck: "false" }) as HTMLTextAreaElement;
      box.value = n.text;
      const save = wordBtn("Saxla", "Dəyişikliyi saxla", () => {
        editNote(n.id, box.value);
        editing = "";
        key = "";
        State.notify();
      });
      const cancel = wordBtn("Ləğv et", "Dəyişmə", () => {
        editing = "";
        key = "";
        State.notify();
      });
      box.addEventListener("keydown", (e) => {
        if (e.key === "Enter" && (e.ctrlKey || !e.shiftKey)) {
          e.preventDefault();
          save.click();
        }
        e.stopPropagation();
      });
      window.setTimeout(() => {
        box.focus();
        box.setSelectionRange(box.value.length, box.value.length);
      }, 40);
      return h("div", { class: "nt-item editing" }, h("div", { class: "nt-main" }, box, h("div", { class: "nt-acts show" }, save, cancel)));
    }
    const copy = iconBtn(ICONS.copy, "Kopyala", (e) => {
      void copyText(n.text).then((ok) => {
        tell(e.currentTarget as HTMLElement, "✓");
        if (!ok) say("Kopyalamaq alınmadı.");
      });
    });
    const pin = iconBtn(ICONS.pin, n.pinned ? "Sabitləməni götür" : "Üstdə sabitlə", () => togglePin(n.id));
    if (n.pinned) pin.classList.add("on");
    const edit = iconBtn(ICONS.pencil, "Düzəlt", () => {
      editing = n.id;
      key = "";
      State.notify();
    });
    const del = iconBtn(ICONS.xmark, "Sil", () => {
      deleteNote(n.id);
      Sound.play("blip");
    }, 11);
    del.classList.add("danger");
    const body = h("div", { class: "nt-text", text: n.text, title: "İki dəfə bas — düzəlt" });
    body.addEventListener("dblclick", () => {
      editing = n.id;
      key = "";
      State.notify();
    });
    return h(
      "div",
      { class: n.pinned ? "nt-item pinned" : "nt-item" },
      h("div", { class: "nt-main" }, body, meta(n)),
      h("div", { class: "nt-acts" }, copy, pin, edit, del),
    );
  }

  function fileRow(n: Note): HTMLElement {
    const f = n.file!;
    const ext = (f.name.split(".").pop() ?? "").slice(0, 4).toUpperCase();
    const badge = h("div", { class: "nt-badge", text: ext || "·" });
    const copy = wordBtn("Kopyala", "Faylı panoya qoy — sonra istədiyin yerə Ctrl+V", (b) => {
      void Native.clipPutFiles([f.path]).then((ok) => {
        if (ok) {
          tell(b, "✓ Ctrl+V");
          Sound.play("attach");
        } else say("Fayl tapılmadı (raftan silinmiş ola bilər).");
      });
    });
    const open = wordBtn("Aç", "Faylı öz proqramı ilə aç", () => {
      void Native.shelfOpen(f.path).then((ok) => {
        if (!ok) void Native.reveal(f.path);
      });
    });
    const conv = wordBtn("Çevir", "Başqa formata çevir", () => {
      void Convert.setPath(f.name, f.path).then(() => actions.setView("convertDash"));
    });
    const folder = iconBtn(ICONS.folder, "Qovluqda göstər", () => void Native.reveal(f.path));
    const pin = iconBtn(ICONS.pin, n.pinned ? "Sabitləməni götür" : "Üstdə sabitlə", () => togglePin(n.id));
    if (n.pinned) pin.classList.add("on");
    const del = iconBtn(ICONS.xmark, "Raftan sil (fayl da silinir)", () => {
      deleteNote(n.id);
      Sound.play("blip");
    }, 11);
    del.classList.add("danger");
    return h(
      "div",
      { class: n.pinned ? "nt-item file pinned" : "nt-item file" },
      badge,
      h("div", { class: "nt-main" }, h("div", { class: "nt-fname", text: f.name, title: f.name }), meta(n)),
      h("div", { class: "nt-acts file" }, copy, open, conv, folder, pin, del),
    );
  }

  function render() {
    const all = sortedNotes(tab);
    const rows = query ? all.filter((n) => n.text.toLowerCase().includes(query)) : all;
    clear(list);
    if (!rows.length) {
      list.append(
        h("div", { class: "nt-empty" },
          h("b", { text: query ? "Heç nə tapılmadı." : tab === "text" ? "Hələ qeyd yoxdur." : "Raf boşdur." }),
          h("span", {
            text: query
              ? "Başqa söz yoxla."
              : tab === "text"
                ? "Aşağıya yaz və Enter bas. Siçan düyməsi ilə seçdiyin mətn də bura düşür."
                : "Fayl at və ya Explorer-də faylı kopyala (Ctrl+C) — özü bura düşəcək. Lazım olanda “Kopyala” ilə geri götür.",
          })),
      );
      return;
    }
    for (const n of rows.slice(0, 80)) list.append(n.kind === "file" ? fileRow(n) : textRow(n));
  }

  return {
    el,
    sync() {
      // Looking at the notes clears the "new" mark on the tab.
      if (State.unseen) {
        State.unseen = 0;
        State.notify();
      }
      const texts = sortedNotes("text");
      const files = sortedNotes("file");
      tabText.textContent = `Qeydlər · ${texts.length}`;
      tabFile.textContent = `Fayllar · ${files.length}`;
      tabText.classList.toggle("on", tab === "text");
      tabFile.classList.toggle("on", tab === "file");
      textBar.style.display = tab === "text" ? "" : "none";
      fileBar.style.display = tab === "file" ? "" : "none";
      const on = tab === "text" ? store.prefs.copyText : store.prefs.copyFiles;
      watchChip.classList.toggle("on", on);
      watchChip.textContent = tab === "text"
        ? on ? "● Kopyalanan mətn gəlir" : "○ Kopyalanan mətn: söndürülüb"
        : on ? "● Kopyalanan fayl gəlir" : "○ Kopyalanan fayl: söndürülüb";
      watchChip.title = "Basanda açılır/söndürülür";

      const k = [tab, query, editing, (tab === "text" ? texts : files).map((n) => `${n.id}${n.pinned ? "*" : ""}${n.text.length}`).join(",")].join("|");
      if (k !== key) {
        key = k;
        render();
      }
    },
    focus() {
      if (tab === "text") input.focus();
    },
  };
}
