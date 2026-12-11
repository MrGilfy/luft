import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { embedded, REPEAT_MS, SOUNDS, soundFor, sounds } from "./sound";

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
