// Entry point: boot the bridge, wire the island, start the greeting.

import "./style.css";
import { Bridge, IS_TAURI, onEvent } from "./core/bridge";
import { Sound } from "./core/sound";
import { State, type Settings } from "./core/state";
import { Island } from "./island/island";
import { registerHookHandlers } from "./island/hooks";
import { registerMessageHandlers } from "./island/messages";
import { registerIntegrationHandlers, refreshConfigured } from "./island/integrations";
import { startDexRuntime, waitForStage } from "./dex/runtime";
import { preloadSprites } from "./mochi/sprites";

async function main() {
  const root = document.getElementById("root");
  if (!root) return;

  void Sound.preload();
  preloadSprites();

  const island = new Island(root);

  const boot = await Bridge.boot();
  if (boot) {
    State.settings = { ...State.settings, ...boot.settings };
  }
  // One-time move to the DeX pills (WhatsApp, Vercel, GitHub, Instagram).
  if (boot && !localStorage.getItem("dex.pills.v1")) {
    localStorage.setItem("dex.pills.v1", "1");
    State.settings.activeIntegrations = ["integration_whatsapp", "integration_vercel", "integration_github", "integration_instagram"];
    void Bridge.saveSettings(State.settings);
  }
  island.applySettings();
  State.loadIntegrationTasks();
  if (boot && !boot.cursorPoll) island.followPageCursor();

  await onEvent<{ x: number; y: number }>("cursor", ({ x, y }) => island.onCursor(x, y));

  /** Pause has to reach Rust too, or the pollers keep calling out. */
  const setPaused = (on: boolean) => {
    if (State.paused === on) return;
    State.paused = on;
    void Bridge.setPaused(on);
  };

  await onEvent<string>("tray", (what) => {
    switch (what) {
      case "settings":
        setPaused(false);
        void Bridge.openSettingsWindow();
        break;
      case "open":
        setPaused(false);
        island.alert(State.defaultView());
        break;
      case "pause":
        setPaused(!State.paused);
        if (State.paused) island.fsm.forceHidden();
        else island.reveal();
        break;
    }
  });

  await onEvent<null>("screen-changed", () => void Bridge.reposition());

  // The settings window writes preferences; apply them here without a restart.
  await onEvent<Settings>("settings-changed", (s) => {
    State.settings = { ...State.settings, ...s };
    island.applySettings();
    State.loadIntegrationTasks();
    void refreshConfigured();
  });

  registerHookHandlers(island);
  registerIntegrationHandlers(island);
  registerMessageHandlers(island);

  // The short opening runs in its own window first; the island appears when it is done.
  await waitForStage();
  island.reveal();
  startDexRuntime(island);

  // In a plain browser there is no wake strip behind the cursor: make the whole
  // page wake the island so the visuals can be checked with `npm run dev`.
  if (!IS_TAURI) {
    (window as unknown as { __island: Island; __state: typeof State }).__island = island;
    (window as unknown as { __state: typeof State }).__state = State;
    document.addEventListener("click", () => Sound.resume(), { once: true });
  }
}

void main();
