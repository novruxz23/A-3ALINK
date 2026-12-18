// What DeX does in the background once the opening is over: waits for the
// opening, watches the clipboard (copied files and text land in the notes) and
// looks at which Office apps are installed.

import { Bridge, IS_TAURI, onEvent, type ClipPayload } from "../core/bridge";
import { Sound } from "../core/sound";
import { State } from "../core/state";
import type { Island } from "../island/island";
import { DexLive } from "./live";
import { Native } from "./native";
import { addFileNote, addTextNote, store } from "./store";

/** Resolves when the opening has been completed in this run of the program. */
export async function waitForStage(): Promise<void> {
  if (!IS_TAURI) return;
  const launch = await Native.launchId();
  const done = () => launch !== 0 && store.data.launchId === launch;
  if (done()) return;
  await new Promise<void>((resolve) => {
    const off = store.subscribe(() => {
      if (done()) {
        off();
        resolve();
      }
    });
    void onEvent("dex-stage-done", () => {
      off();
      resolve();
    });
  });
}

export function startDexRuntime(island: Island) {
  // Clipboard → notes. The shelf copy is made by Rust; the note only points to it.
  void onEvent<ClipPayload>("dex-clip", (c) => {
    if (State.paused) return;
    if (c.kind === "text") {
      if (!store.prefs.copyText || !c.text) return;
      addTextNote(c.text, "kopyalandı");
    } else {
      if (!store.prefs.copyFiles) return;
      for (const p of c.paths) {
        void Bridge.ingestFile(p)
          .then((f) => {
            addFileNote(f, "kopyalandı");
            State.unseen++;
            Sound.play("attach");
            State.notify();
          })
          .catch(() => {});
      }
      return;
    }
    State.unseen++;
    Sound.play("attach");
    State.notify();
  });

  // The clipboard watcher follows the two switches in the settings.
  let lastWatch = "";
  const syncWatch = () => {
    const key = `${store.prefs.copyFiles}|${store.prefs.copyText}`;
    if (key === lastWatch) return;
    lastWatch = key;
    void Native.clipWatch(store.prefs.copyFiles, store.prefs.copyText);
  };
  syncWatch();
  store.subscribe(() => {
    syncWatch();
    State.notify();
  });

  // Office: what is really installed, checked now and every two minutes.
  async function office() {
    const apps = (await Native.office()) ?? [];
    DexLive.office = apps;
    DexLive.officeAt = Date.now();
    State.notify();
  }
  window.setTimeout(() => void office(), 4000);
  window.setInterval(() => void office(), 120_000);
  void island;
}
