// Calls into the Rust side for DeX's own features. Outside Tauri (plain browser
// during development) they quietly return nothing.

import { invoke } from "@tauri-apps/api/core";
import { IS_TAURI } from "../core/bridge";

async function call<T>(cmd: string, args?: Record<string, unknown>, fallback: T | null = null): Promise<T | null> {
  if (!IS_TAURI) return fallback;
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    console.error(`[dex] ${cmd} failed`, err);
    return fallback;
  }
}

export interface OfficeApp { id: string; name: string; installed: boolean }
export interface ConvOpt { target: string; label: string; available: boolean; reason: string }
export interface Written { path: string; name: string; bytes: number }

export const Native = {
  launchId: async (): Promise<number> => (await call<{ launchId: number }>("boot"))?.launchId ?? 0,
  stageShow: () => call<void>("stage_show"),
  stageDone: () => call<void>("stage_done"),
  settingsOpen: () => call<void>("open_settings_window"),
  office: () => call<OfficeApp[]>("office_status", undefined, []),
  officeLaunch: (id: string) => call<boolean>("office_launch", { id }, false),
  convertOptions: (ext: string) => call<ConvOpt[]>("convert_options", { ext }, []),
  reveal: (path: string) => call<void>("reveal_path", { path }),
  /** DeX starts with Windows. */
  setAutostart: (on: boolean) => call<boolean>("set_autostart", { on }, false),

  // ── The shelf: files kept for the notes ───────────────────────────────────
  /** Deletes a shelf file (anything outside the shelf is refused by Rust). */
  shelfRemove: (path: string) => call<boolean>("shelf_remove", { path }, false),
  /** Shows the shelf folder in Explorer. */
  shelfReveal: () => call<void>("shelf_reveal"),
  /** Opens a shelf file with its own program (programs and scripts are only shown in their folder). */
  shelfOpen: (path: string) => call<boolean>("shelf_open", { path }, false),
  /** Puts shelf files back on the clipboard as a file list, ready to paste anywhere. */
  clipPutFiles: (paths: string[]) => call<boolean>("clip_put_files", { paths }, false),
  /** Starts or stops the clipboard watcher: copied files (and, if asked, copied text) arrive in the notes. */
  clipWatch: (files: boolean, text: boolean) => call<void>("clip_watch", { files, text }),

  async convertPath(path: string, target: string): Promise<{ ok: true; file: Written } | { ok: false; reason: string }> {
    if (!IS_TAURI) return { ok: false, reason: "Çevirmə yalnız DeX proqramında işləyir." };
    try {
      return { ok: true, file: await invoke<Written>("convert_path", { path, target }) };
    } catch (err) {
      return { ok: false, reason: String(err).replace(/^Error:\s*/, "") };
    }
  },
  whyNot: (src: string, target: string) => call<string>("convert_why_not", { src, target }, ""),

  async convert(file: File, target: string): Promise<{ ok: true; file: Written } | { ok: false; reason: string }> {
    if (!IS_TAURI) return { ok: false, reason: "Çevirmə yalnız DeX proqramında işləyir." };
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      const out = await invoke<Written>("convert_bytes", buf, {
        headers: { "x-name": encodeURIComponent(file.name), "x-target": target },
      });
      return { ok: true, file: out };
    } catch (err) {
      return { ok: false, reason: String(err).replace(/^Error:\s*/, "") };
    }
  },
};
