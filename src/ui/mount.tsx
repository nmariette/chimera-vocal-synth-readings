import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { PRESETS } from "./body.ts";
import { useStore } from "./store.ts";
import { readingIdOf, useSpeech } from "./speech.ts";
import { engine } from "../audio/AudioEngine.ts";
import { inPlugin } from "../audio/pluginBridge.ts";

export async function mount(root: HTMLElement): Promise<void> {
  // the stores start from the plugin's state, or a first render would show (and a control could send) defaults
  if (inPlugin) await (await import("./pluginState.ts")).attachToPlugin();
  else {
    // A direct listening link: ?reading=en-california, or `?voice=california`, the name it had.
    // The first press of Speak starts audio, as usual.
    const query = new URLSearchParams(window.location.search);
    const asked = query.get("reading") ?? (query.get("voice") === "california" ? "california" : null);
    if (asked) {
      useStore.getState().setMode("speak");
      useStore.getState().setBody(PRESETS.female);
      useSpeech.setState({ openInEnglish: true, reading: readingIdOf(asked) });
    }
  }
  // console/debug handle (used by the browser smoke test)
  (window as unknown as { __chimeraEngine: typeof engine }).__chimeraEngine = engine;
  root.replaceChildren();
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
