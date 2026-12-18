// DeX's own settings: its name, what lands in the notes, the shelf folder and Office.
// Nothing here is ever sent anywhere.

import { h, clear } from "../views/dom";
import { Native } from "../dex/native";
import { DEFAULT_NAME, deleteAllNotes, fmtBytes, setPrefs, store } from "../dex/store";

function section(title: string, ...kids: (HTMLElement | null)[]): HTMLElement {
  return h("section", { class: "dexsec" }, h("h2", {}, h("span", { text: title })), ...kids.filter((k): k is HTMLElement => !!k));
}

function toggle(on: boolean, onChange: (v: boolean) => void): HTMLElement {
  const el = h("button", { class: on ? "switch on" : "switch", "aria-pressed": on });
  el.addEventListener("click", () => {
    const next = !el.classList.contains("on");
    el.classList.toggle("on", next);
    onChange(next);
  });
  return el;
}

function dexSection(): HTMLElement {
  const name = h("input", { type: "text", maxlength: "24", spellcheck: "false", placeholder: DEFAULT_NAME, value: store.prefs.name, style: "flex:1 1 auto;min-width:0" }) as HTMLInputElement;
  const saveName = () => {
    setPrefs({ name: name.value });
    name.value = store.prefs.name;
  };
  name.addEventListener("change", saveName);
  const reset = h("button", { text: "Sıfırla", onclick: () => { name.value = DEFAULT_NAME; saveName(); } });

  const info = h("div", { class: "hint" });
  const count = () => {
    const files = store.data.notes.filter((n) => n.kind === "file");
    const total = files.reduce((s, n) => s + (n.file?.size ?? 0), 0);
    info.textContent = `${store.data.notes.length - files.length} mətn qeydi, ${files.length} fayl (${fmtBytes(total)}).`;
  };
  count();
  store.subscribe(count);

  const del = h("button", { class: "danger", text: "Bütün qeydləri sil" });
  let armed = false;
  del.addEventListener("click", () => {
    if (!armed) {
      armed = true;
      del.textContent = "Əminsən? Yenə bas";
      window.setTimeout(() => { armed = false; del.textContent = "Bütün qeydləri sil"; }, 3000);
      return;
    }
    armed = false;
    deleteAllNotes();
    del.textContent = "Bütün qeydləri sil";
  });

  return section(
    "DeX",
    h("div", { class: "row" }, h("label", { text: "Adı" }), name, reset),
    h("div", { class: "row" },
      h("label", { text: "Kopyalanan fayllar qeydlərə düşsün" }),
      toggle(store.prefs.copyFiles, (v) => setPrefs({ copyFiles: v })),
      h("span", { class: "hint", text: "Explorer-də Ctrl+C etdiyin fayl DeX-in qovluğuna kopyalanır" }),
    ),
    h("div", { class: "row" },
      h("label", { text: "Kopyalanan mətn də düşsün" }),
      toggle(store.prefs.copyText, (v) => setPrefs({ copyText: v })),
    ),
    h("div", { class: "row" },
      h("button", { text: "Fayl qovluğunu aç", onclick: () => void Native.shelfReveal() }),
      del,
    ),
    info,
    h("div", { class: "hint", text: "Qeydlər və fayllar yalnız bu kompüterdə saxlanılır. Heç bir saytla əlaqə yoxdur." }),
  );
}

function officeSection(): HTMLElement {
  const list = h("div", { class: "office" });
  const draw = async () => {
    const apps = (await Native.office()) ?? [];
    clear(list);
    if (!apps.length) return list.append(h("div", { class: "hint", text: "Office statusu yalnız Windows-da DeX proqramında görünür." }));
    for (const a of apps) list.append(h("div", { class: "row" }, h("i", { class: "dot", style: `background:${a.installed ? "#22c55e" : "#7a869f"}` }), h("span", { text: a.name }), h("span", { class: "hint", text: a.installed ? "quraşdırılıb" : "tapılmadı" })));
  };
  void draw();
  return section("Office proqramları", h("div", { class: "hint", text: "Bu kompüterdə quraşdırılmış Microsoft Office proqramları (Windows-dan oxunur)." }), list, h("div", { class: "row" }, h("button", { text: "Yenilə", onclick: () => void draw() })));
}

export function dexSections(): HTMLElement[] {
  return [dexSection(), officeSection()];
}
