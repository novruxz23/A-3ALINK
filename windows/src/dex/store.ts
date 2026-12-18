// DeX's own data: the notes, the shelf of files and a few preferences.
//
// Everything lives on this computer. It is one JSON document in localStorage, so
// every DeX window (the opening, the island, the settings window) reads the same
// thing, and it is kept in step through a BroadcastChannel. The files themselves
// are not in here: they sit in %LOCALAPPDATA%\DeX\shelf and the notes only point at them.
//
// Nothing in this file talks to a server.

import { Native } from "./native";

/** What DeX is called, unless the user renames it in Settings. */
export const DEFAULT_NAME = "A<3A";

export type NoteSource = "yazıldı" | "kopyalandı" | "atıldı" | "seçildi";

export interface ShelfFile {
  name: string;
  path: string;
  size: number;
}

export interface Note {
  id: string;
  /** "text": a written (or copied) note. "file": a file on the shelf. */
  kind: "text" | "file";
  text: string;
  at: number;
  pinned: boolean;
  source: NoteSource;
  file?: ShelfFile;
}

export interface Prefs {
  /** DeX's name on the island. */
  name: string;
  /** Files copied in Explorer land in the notes by themselves. */
  copyFiles: boolean;
  /** Text copied anywhere lands in the notes too (off until the user asks for it). */
  copyText: boolean;
  /** The opening (logo + "Hazırlanır") has been shown once. */
  introSeen: boolean;
}

export interface DexData {
  v: 2;
  prefs: Prefs;
  notes: Note[];
  /** Which run of the program has finished its opening (see waitForStage). */
  launchId: number;
}

const KEY = "dex.notes.v2";
/** Left behind by the old class/teacher version: removed on sight. */
const OLD_KEYS = ["dex.data.v1"];
const MAX_NOTES = 400;
const MAX_TEXT = 8000;

function uid(): string {
  const a = new Uint8Array(7);
  crypto.getRandomValues(a);
  return "n" + Array.from(a, (b) => b.toString(36).padStart(2, "0")).join("").slice(0, 11);
}

function blank(): DexData {
  return {
    v: 2,
    prefs: { name: DEFAULT_NAME, copyFiles: true, copyText: false, introSeen: false },
    notes: [],
    launchId: 0,
  };
}

type Listener = () => void;

class Store {
  data: DexData = blank();
  private listeners = new Set<Listener>();
  private channel: BroadcastChannel | null = null;

  constructor() {
    for (const k of OLD_KEYS) {
      try {
        localStorage.removeItem(k);
      } catch {
        /* storage blocked: nothing to remove */
      }
    }
    this.load();
    try {
      this.channel = new BroadcastChannel("dex-store");
      this.channel.onmessage = () => {
        this.load();
        this.emit();
      };
    } catch {
      /* no BroadcastChannel: the storage event below is the fallback */
    }
    window.addEventListener("storage", (e) => {
      if (e.key === KEY) {
        this.load();
        this.emit();
      }
    });
  }

  private load() {
    try {
      const raw = localStorage.getItem(KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as Partial<DexData>;
        const base = blank();
        this.data = {
          v: 2,
          prefs: { ...base.prefs, ...(parsed.prefs ?? {}) },
          notes: Array.isArray(parsed.notes) ? parsed.notes : [],
          launchId: typeof parsed.launchId === "number" ? parsed.launchId : 0,
        };
        if (!this.data.prefs.name.trim()) this.data.prefs.name = DEFAULT_NAME;
      } else {
        this.save();
      }
    } catch {
      this.data = blank();
    }
  }

  private save() {
    try {
      localStorage.setItem(KEY, JSON.stringify(this.data));
    } catch {
      /* storage full or blocked: the session still works in memory */
    }
  }

  /** Change the data, store it, tell the other windows and the listeners. */
  update(fn: (d: DexData) => void) {
    this.load();
    fn(this.data);
    this.save();
    this.channel?.postMessage(1);
    this.emit();
  }

  subscribe(fn: Listener): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  private emit() {
    for (const l of this.listeners) l();
  }

  get prefs(): Prefs {
    return this.data.prefs;
  }
}

export const store = new Store();

/** DeX's name as it is shown on the island. */
export function dexName(): string {
  return store.prefs.name.trim() || DEFAULT_NAME;
}

export function setPrefs(patch: Partial<Prefs>) {
  store.update((d) => {
    d.prefs = { ...d.prefs, ...patch };
    d.prefs.name = d.prefs.name.trim().slice(0, 24) || DEFAULT_NAME;
  });
}

// ── Notes ─────────────────────────────────────────────────────────────────────

/** Pinned first, then the newest. */
export function sortedNotes(kind: Note["kind"]): Note[] {
  return store.data.notes
    .filter((n) => n.kind === kind)
    .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.at - a.at);
}

function trim(d: DexData) {
  // Over the limit: the oldest unpinned notes go, and their files with them.
  while (d.notes.length > MAX_NOTES) {
    let idx = -1;
    let oldest = Infinity;
    d.notes.forEach((n, i) => {
      if (!n.pinned && n.at < oldest) {
        oldest = n.at;
        idx = i;
      }
    });
    if (idx < 0) break;
    const [gone] = d.notes.splice(idx, 1);
    if (gone.file) void Native.shelfRemove(gone.file.path);
  }
}

/** A written, copied or picked piece of text. Returns the note, or null when it was empty or already there. */
export function addTextNote(text: string, source: NoteSource): Note | null {
  const t = text.replace(/\r\n/g, "\n").trim().slice(0, MAX_TEXT);
  if (!t) return null;
  // Copying the same text twice (or copying a note DeX itself put on the clipboard) adds nothing.
  if (source === "kopyalandı" && store.data.notes.some((n) => n.kind === "text" && n.text === t)) return null;
  const note: Note = { id: uid(), kind: "text", text: t, at: Date.now(), pinned: false, source };
  store.update((d) => {
    d.notes.unshift(note);
    trim(d);
  });
  return note;
}

/** A file that is already on the shelf. */
export function addFileNote(file: ShelfFile, source: NoteSource): Note {
  const note: Note = { id: uid(), kind: "file", text: file.name, at: Date.now(), pinned: false, source, file };
  store.update((d) => {
    d.notes.unshift(note);
    trim(d);
  });
  return note;
}

export function editNote(id: string, text: string) {
  const t = text.replace(/\r\n/g, "\n").trim().slice(0, MAX_TEXT);
  if (!t) return;
  store.update((d) => {
    const n = d.notes.find((x) => x.id === id);
    if (n && n.kind === "text") n.text = t;
  });
}

export function togglePin(id: string) {
  store.update((d) => {
    const n = d.notes.find((x) => x.id === id);
    if (n) n.pinned = !n.pinned;
  });
}

/** Deletes a note; a file note takes its shelf copy with it. */
export function deleteNote(id: string) {
  const note = store.data.notes.find((n) => n.id === id);
  if (!note) return;
  if (note.file) void Native.shelfRemove(note.file.path);
  store.update((d) => {
    d.notes = d.notes.filter((n) => n.id !== id);
  });
}

/** Everything: all notes and every file on the shelf. */
export function deleteAllNotes() {
  for (const n of store.data.notes) if (n.file) void Native.shelfRemove(n.file.path);
  store.update((d) => {
    d.notes = [];
  });
}

export const fmtBytes = (n: number): string =>
  n >= 1_048_576 ? `${(n / 1_048_576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`;

export function fmtTime(at: number): string {
  const d = new Date(at);
  const now = new Date();
  const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  if (d.toDateString() === now.toDateString()) return hm;
  return `${String(d.getDate()).padStart(2, "0")}.${String(d.getMonth() + 1).padStart(2, "0")} ${hm}`;
}
