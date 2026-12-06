// The opening of DeX: the logo with its eyes and a short "Hazırlanır" bar, then
// the island. After the first run it finishes at once.

import "./stage.css";
import { IS_TAURI } from "../core/bridge";
import { Native } from "../dex/native";
import { store, setPrefs } from "../dex/store";
import { Eyes, type EyeSpec } from "./eyes";

const LOGO = "/dex/logo.png";
// Eyes, in the logo's own pixels.
const LOGO_EYES: EyeSpec[] = [{ x: 668.9, y: 351.3, w: 14, h: 34 }, { x: 720.9, y: 345.3, w: 11, h: 32 }];

const app = document.getElementById("app") as HTMLElement;
const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls = "", html = ""): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html) e.innerHTML = html;
  return e;
}

function preload(src: string): Promise<void> {
  return new Promise((resolve) => {
    const i = new Image();
    i.onload = () => resolve();
    i.onerror = () => resolve();
    i.src = src;
  });
}

async function splash(minMs: number): Promise<void> {
  const s = el("div", "splash");
  s.append(el("div", "halo"));
  const wrap = el("div", "logo-wrap");
  const fl = el("div", "float");
  const logo = new Image();
  logo.src = LOGO;
  logo.draggable = false;
  fl.append(logo);
  wrap.append(fl);
  s.append(wrap);
  const prep = el("div", "prep", `<div class="t">Hazırlanır<span class="dots"></span></div><div class="bar"><i></i></div>`);
  s.append(prep);
  app.append(s);
  const eyes = new Eyes(fl, LOGO_EYES, 1280, 720, 1);
  const t0 = performance.now();
  const bar = prep.querySelector(".bar i") as HTMLElement;
  const loading = preload(LOGO);

  await wait(1800);
  prep.classList.add("on");
  const tick = window.setInterval(() => {
    const p = Math.min(1, (performance.now() - t0 - 1800) / Math.max(400, minMs - 1800));
    bar.style.width = `${Math.round(p * 100)}%`;
  }, 120);
  await loading;
  const rest = minMs - (performance.now() - t0);
  if (rest > 0) await wait(rest);
  bar.style.width = "100%";
  await wait(260);
  clearInterval(tick);
  s.classList.add("out");
  await wait(900);
  eyes.destroy();
  s.remove();
}

async function main() {
  const launchId = await Native.launchId();
  if (!store.prefs.introSeen) {
    await splash(4500);
    setPrefs({ introSeen: true });
  }
  store.update((d) => {
    d.launchId = launchId;
  });
  if (IS_TAURI) await Native.stageDone();
  else window.location.href = "/index.html";
}

void main();
