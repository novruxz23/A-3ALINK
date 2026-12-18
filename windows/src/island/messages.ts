// Messages that arrive in other apps → a card on the island (can be kept as a note).

import { onEvent } from "../core/bridge";
import { Sound } from "../core/sound";
import { State, type IncomingMessage } from "../core/state";
import { addTextNote } from "../dex/store";
import type { PickedInfo } from "../core/state";
import type { Island } from "./island";

export function registerMessageHandlers(island: Island) {
  void onEvent<IncomingMessage>("dex-message", (m) => {
    if (State.paused) return;
    // The last five notifications are always kept, even when the card is not shown.
    State.notifs = [
      { id: m.id, app: m.app, appId: m.appId, title: m.title, body: m.body, at: Date.now() },
      ...State.notifs.filter((n) => n.id !== m.id),
    ].slice(0, 5);
    // WhatsApp / Instagram: their hat shows a mark until it is opened.
    const hay = `${m.appId} ${m.app}`.toLowerCase();
    const pill = hay.includes("whatsapp") ? "integration_whatsapp" : hay.includes("instagram") ? "integration_instagram" : null;
    if (pill && State.focusId !== pill) State.setPillBadge(pill, "approval");
    State.notify();
    // Do not pull the island away from a chat the user is typing in.
    if (State.mode === "expanded" && (State.view === "notes" || State.view === "message")) return;
    State.incoming = m;
    Sound.play("finish");
    island.alert("message");
  });

  // The mouse button: one click was captured (or the helper stopped).
  void onEvent<PickedInfo>("dex-pick", (p) => {
    if (State.paused) return;
    const text = (p.text ?? "").trim();
    if (!text) return;
    addTextNote(text, "seçildi");
    State.unseen++;
    Sound.play("attach");
    State.notify();
  });
  void onEvent<boolean>("dex-pick-end", () => {
    State.pickActive = false;
    State.notify();
  });
}
