/**
 * A direct listening link opens the accent it names. `?accent=<id>` names it; `?voice=california`
 * is the link's old name and still opens California. The page's resolution is `askedAccent`.
 */
import { describe, expect, mock, test } from "bun:test";
import { initEngine } from "./harness.ts";

await initEngine();
// the audio engine needs the worklet bundler; the accent link does not play anything
mock.module("../src/audio/AudioEngine.ts", () => ({ engine: { onPlanned: () => () => undefined, voiceClock: () => 0, schedule: () => 1 } }));
const { askedAccent } = await import("../src/ui/speech.ts");

describe("a direct listening link", () => {
  test("?voice=california opens the California accent, as it always did", () => {
    expect(askedAccent("?voice=california")).toBe("en-california");
  });

  test("?accent= names an accent by its id", () => {
    expect(askedAccent("?accent=en-california")).toBe("en-california");
    expect(askedAccent("?accent=en-australian")).toBe("en-australian");
  });

  test("?accent=california, the old name, also resolves to the California accent", () => {
    expect(askedAccent("?accent=california")).toBe("en-california");
  });

  test("a voice other than california is not an accent link", () => {
    expect(askedAccent("?voice=original")).toBeNull();
    expect(askedAccent("?voice=")).toBeNull();
  });

  test("no link, no accent", () => {
    expect(askedAccent("")).toBeNull();
  });
});
