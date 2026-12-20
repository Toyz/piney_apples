/**
 * Cleanroom Web Audio synthesizer for subtle ALTIMIT-inspired UI tones.
 * Zero external audio files; silent unless explicitly enabled in Audio or top bar.
 */
import { sfxEnabled } from "./data";

export type Tone = "move" | "confirm" | "back" | "gate";

let ctx: AudioContext | null = null;

function audio(): AudioContext | null {
  if (typeof AudioContext === "undefined") return null;
  if (!ctx) ctx = new AudioContext();
  if (ctx.state === "suspended") void ctx.resume();
  return ctx;
}

/** Play a short geometric synth chirp. `force` lets the Audio sound test preview even when muted. */
export function playTone(kind: Tone, force = false) {
  if (!force && !sfxEnabled.peek()) return;
  const ac = audio();
  if (!ac) return;
  const now = ac.currentTime;

  const note = (freq: number, start: number, dur: number, type: OscillatorType, gain: number, endFreq?: number) => {
    const osc = ac.createOscillator();
    const g = ac.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, now + start);
    if (endFreq) osc.frequency.exponentialRampToValueAtTime(endFreq, now + start + dur);
    g.gain.setValueAtTime(0.0001, now + start);
    g.gain.linearRampToValueAtTime(gain, now + start + 0.008);
    g.gain.exponentialRampToValueAtTime(0.0001, now + start + dur);
    osc.connect(g);
    g.connect(ac.destination);
    osc.start(now + start);
    osc.stop(now + start + dur + 0.015);
  };

  switch (kind) {
    case "move":
      note(880, 0, 0.045, "triangle", 0.035, 1040);
      break;
    case "confirm":
      note(660, 0, 0.07, "sine", 0.05);
      note(990, 0.045, 0.11, "triangle", 0.045);
      break;
    case "back":
      note(560, 0, 0.06, "triangle", 0.04, 390);
      break;
    case "gate":
      note(440, 0, 0.14, "sine", 0.045);
      note(659.25, 0.055, 0.18, "sine", 0.04);
      note(880, 0.11, 0.24, "triangle", 0.035);
      break;
  }
}
