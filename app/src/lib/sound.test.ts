import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { embedded, REPEAT_MS, SOUNDS, soundFor, sounds } from "./sound";
import { settings } from "./settings.svelte";

describe("sounds", () => {
  it("picks the sound from the move", () => {
    expect(soundFor("e4")).toBe("move");
    expect(soundFor("Nxe5")).toBe("capture");
    expect(soundFor("O-O")).toBe("castle");
    expect(soundFor("O-O-O+")).toBe("check");
    expect(soundFor("e8=Q")).toBe("promote");
    expect(soundFor("exd8=Q+")).toBe("check");
    expect(soundFor("Qxf7#")).toBe("end");
    expect(soundFor("Kf2", true)).toBe("end");
  });

  it("has every sound built in", () => {
    expect(embedded()).toEqual([...SOUNDS].sort());
  });

  describe("playing", () => {
    const { enabled, volume } = settings.value.sound;
    let started: number[];
    let made: number;
    let fail: string | null;
    class Context {
      state = "running";
      destination = {};
      constructor() {
        if (fail === "context") throw new Error("no device");
        made++;
      }
      resume = () => Promise.resolve();
      decodeAudioData = () => (fail === "decode" ? Promise.reject(new Error("bad data")) : Promise.resolve({ duration: 0.2 }));
      createGain = () => ({ gain: { value: 1 }, connect: () => {} });
      createBufferSource = () => {
        let gain: { gain: { value: number } };
        return { connect: (g: typeof gain) => ((gain = g), g), start: () => void started.push(gain.gain.value), stop: () => {} };
      };
    }
    /** A fresh player, since the context and the decoded sounds are kept. */
    const player = () => new (sounds.constructor as new () => typeof sounds)();
    const settled = () => new Promise((r) => setTimeout(r));
    beforeEach(() => {
      started = [];
      made = 0;
      fail = null;
      vi.stubGlobal("AudioContext", Context);
      vi.spyOn(console, "warn").mockImplementation(() => {});
      settings.value.sound = { enabled: true, volume: 70 };
    });
    afterEach(() => {
      vi.unstubAllGlobals();
      vi.restoreAllMocks();
      settings.value.sound = { enabled, volume };
    });

    it("sets the volume inside the app", async () => {
      player().play("move");
      await settled();
      expect(started).toEqual([0.7]);
    });

    it("opens no audio output at volume 0 or with sounds off", async () => {
      settings.value.sound = { enabled: true, volume: 0 };
      player().play("move");
      player().play("move", true); // the sound test is no exception
      settings.value.sound = { enabled: false, volume: 70 };
      player().play("move");
      await settled();
      expect([made, started]).toEqual([0, []]);
      player().play("move", true);
      await settled();
      expect([made, started]).toEqual([1, [0.7]]);
    });

    it.each([["context", "no audio output: Error: no device"], ["decode", "move cannot be decoded: Error: bad data"]])("says once that a sound failed (%s)", async (what, message) => {
      fail = what;
      const p = player();
      p.play("move");
      p.play("move");
      await settled();
      expect(vi.mocked(console.warn).mock.calls).toEqual([["sound:", message]]);
    });
  });

  describe("stepping", () => {
    let played: string[];
    beforeEach(() => {
      vi.useFakeTimers();
      played = [];
      vi.spyOn(sounds, "play").mockImplementation((id) => void played.push(id));
    });
    afterEach(() => {
      vi.useRealTimers();
      vi.restoreAllMocks();
    });

    it("plays a single step at once and a held key only for the last move", () => {
      vi.advanceTimersByTime(1000);
      sounds.step("move");
      expect(played).toEqual(["move"]);
      for (const id of ["capture", "move", "check"] as const) {
        vi.advanceTimersByTime(30);
        sounds.step(id);
      }
      expect(played).toEqual(["move"]);
      vi.advanceTimersByTime(REPEAT_MS);
      expect(played).toEqual(["move", "check"]);
    });
  });
});
