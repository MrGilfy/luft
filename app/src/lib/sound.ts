// Sounds while stepping through moves (review and analysis), and for puzzles and drills. The files are in
// `src/assets/sounds/` (Kenney, CC0; THIRD-PARTY-NOTICES.md), one per event, so a file can be
// swapped without touching the code.
//
// They are built into the bundle and played with the Web Audio API. In the packaged app the page
// comes from Tauri's own `tauri://` scheme, and WebKitGTK loads neither `<audio>` sources nor
// `fetch` from it (only `tauri dev`, served over http, could); decoding bytes we already hold
// works in both.
//
// The volume is set inside the app (a gain node), never on the system's stream: the volume of an
// `<audio>` element would be passed on to it and remembered there, for everything Luft plays.

import { inApp, ipc } from "./ipc";
import { settings } from "./settings.svelte";

export const SOUNDS = ["move", "capture", "castle", "check", "promote", "end", "correct", "wrong"] as const;
export type SoundId = (typeof SOUNDS)[number];

/** Steps closer together than this (a held arrow key) only sound once, for the last one. */
export const REPEAT_MS = 140;

/** The sound for arriving at a move, from its SAN; `last`: the final move of a finished game. */
export function soundFor(san: string, last = false): SoundId {
  if (san.includes("#") || last) return "end";
  if (san.includes("+")) return "check";
  if (san.includes("=")) return "promote";
  if (san.startsWith("O-O")) return "castle";
  if (san.includes("x")) return "capture";
  return "move";
}

/** Each sound file as a base64 `data:` URL, keyed by its path. */
const FILES = import.meta.glob<string>("../assets/sounds/*.ogg", { query: "?inline", import: "default", eager: true });

/** The sounds built into the bundle (all of [`SOUNDS`], unless a file is missing). */
export function embedded(): string[] {
  return Object.keys(FILES).map((path) => path.slice(path.lastIndexOf("/") + 1, -".ogg".length)).sort();
}

function bytes(id: SoundId): ArrayBuffer | null {
  const url = Object.entries(FILES).find(([path]) => path.endsWith(`/${id}.ogg`))?.[1];
  if (!url) return null;
  const binary = atob(url.slice(url.indexOf(",") + 1));
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i);
  return out.buffer;
}

class Sounds {
  private ctx: AudioContext | null = null;
  private buffers = new Map<SoundId, Promise<AudioBuffer | null>>();
  private playing: AudioBufferSourceNode | null = null;
  private lastStep = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private told = new Set<string>();

  /** Writes a failure to Luft's log, each one once: a sound never stops the board. */
  private failed(what: string, error?: unknown) {
    const message = error === undefined ? what : `${what}: ${String(error)}`;
    if (this.told.has(message)) return;
    this.told.add(message);
    console.warn("sound:", message);
    if (inApp) void ipc.soundFailed(message).catch(() => {});
  }

  /** The audio context, made on the first sound (after a click or key, so it may start). */
  private context(): AudioContext | null {
    try {
      this.ctx ??= new AudioContext();
    } catch (e) {
      this.failed("no audio output", e);
      return null;
    }
    if (this.ctx.state === "suspended") this.ctx.resume().catch((e) => this.failed("the audio output does not start", e));
    return this.ctx;
  }

  /** A sound decoded once; `null` if it cannot be (logged). */
  private buffer(ctx: AudioContext, id: SoundId): Promise<AudioBuffer | null> {
    let b = this.buffers.get(id);
    if (!b) {
      const data = bytes(id);
      b = data
        ? ctx.decodeAudioData(data).catch((e) => {
            this.failed(`${id} cannot be decoded`, e);
            return null;
          })
        : Promise.resolve(null);
      if (!data) this.failed(`${id} is missing`);
      this.buffers.set(id, b);
    }
    return b;
  }

  /** Plays a sound now (stopping the one before), if sounds are on. `force`: also when off
   *  (the sound test in the settings). At volume 0 nothing is played at all. */
  play(id: SoundId, force = false) {
    const { enabled, volume } = settings.value.sound;
    if ((!enabled && !force) || volume <= 0) return;
    const ctx = this.context();
    if (!ctx) return;
    const asked = performance.now();
    void this.buffer(ctx, id).then((buffer) => {
      // Only the first decode takes a moment; a sound that comes much later is dropped.
      if (!buffer) return;
      const late = performance.now() - asked;
      if (late > 500) return this.failed(`${id} dropped, ready only after more than half a second`);
      try {
        this.playing?.stop();
      } catch {
        // already ended
      }
      try {
        const gain = ctx.createGain();
        gain.gain.value = Math.min(volume, 100) / 100;
        const source = ctx.createBufferSource();
        source.buffer = buffer;
        source.connect(gain).connect(ctx.destination);
        source.onended = () => {
          if (this.playing === source) this.playing = null;
        };
        source.start();
        this.playing = source;
      } catch (e) {
        this.failed(`${id} cannot be played`, e);
      }
    });
  }

  /** A step through the moves: plays at once, unless the previous step was moments ago (a held
   *  key); then only once the steps stop, for the last one. */
  step(id: SoundId) {
    const now = performance.now();
    const quick = now - this.lastStep < REPEAT_MS;
    this.lastStep = now;
    clearTimeout(this.timer);
    if (quick) this.timer = setTimeout(() => this.play(id), REPEAT_MS);
    else this.play(id);
  }
}

export const sounds = new Sounds();
