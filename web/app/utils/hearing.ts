// Judging a player by ear. Plucked strings ring into the next note, so asking "which one pitch is this?" often
// answers with the note before. Instead we ask only "is the note we're waiting for in there?", and never count
// other sounds against the player.

import type { PlayedNote } from './types'

export const frequencyOf = (pitch: number) => 440 * 2 ** ((pitch - 69) / 12)

/** Strength of a pitch: its first few overtones, each taken at its strongest point within a third of a semitone. */
function strength(spectrum: Float32Array, hertzPerBin: number, pitch: number): number {
  let sum = 0
  for (let overtone = 1; overtone <= 4; overtone++) {
    const centre = (frequencyOf(pitch) * overtone) / hertzPerBin
    const from = Math.max(1, Math.round(centre * 2 ** (-0.33 / 12)))
    const to = Math.min(spectrum.length - 1, Math.round(centre * 2 ** (0.33 / 12)))
    let peak = 0
    for (let bin = from; bin <= to; bin++) peak = Math.max(peak, spectrum[bin]!)
    sum += peak / overtone ** 0.5
  }
  return sum
}

/**
 * Is `pitch` sounding in this spectrum (plain magnitudes, not decibels)?
 * It has to stand out from the notes around it, apart from the ones known to be still ringing.
 */
export function hears(spectrum: Float32Array, hertzPerBin: number, pitch: number, ringing: number[] = []): boolean {
  const wanted = strength(spectrum, hertzPerBin, pitch)
  let rival = 0
  for (let step = -5; step <= 5; step++) {
    if (step === 0 || ringing.includes(pitch + step)) continue
    // A neighbour one semitone from a ringing note catches some of its sound, so it is no fair rival either.
    if (ringing.some((r) => Math.abs(r - pitch - step) === 1)) continue
    rival = Math.max(rival, strength(spectrum, hertzPerBin, pitch + step))
  }
  return wanted > 0 && wanted >= rival * 1.15
}

export interface Moment {
  /** Position in the tune, in quarter notes. */
  at: number
  spectrum: Float32Array
}

/** Follows one pass through some bars, ticking off notes as they are heard. */
export class Listener {
  readonly heard = new Set<PlayedNote>()
  private readonly sightings = new Map<PlayedNote, number>()

  /** `slack` is how early or late a note may be, in quarter notes. */
  constructor(
    private readonly notes: PlayedNote[],
    private readonly hertzPerBin: number,
    private readonly slack: { early: number; late: number },
    /** Other notes that ring along: the chords under the melody. They are never asked for. */
    private readonly along: PlayedNote[] = [],
  ) {}

  hear({ at, spectrum }: Moment): PlayedNote[] {
    const fresh: PlayedNote[] = []
    for (const [i, note] of this.notes.entries()) {
      if (note.at - this.slack.early > at) break
      if (this.heard.has(note) || at > note.at + note.dur + this.slack.late) continue
      const ringing = this.notes.slice(Math.max(0, i - 2), i).map((n) => n.pitch)
      for (const n of this.along) if (n.at <= at + this.slack.early && at < n.at + n.dur + this.slack.late) ringing.push(n.pitch)
      if (!hears(spectrum, this.hertzPerBin, note.pitch, ringing.filter((p) => p !== note.pitch))) continue
      const times = (this.sightings.get(note) ?? 0) + 1
      this.sightings.set(note, times)
      if (times < 2) continue // one glimpse could be the scrape of a pick
      this.heard.add(note)
      fresh.push(note)
    }
    return fresh
  }

  missed(): PlayedNote[] {
    return this.notes.filter((n) => !this.heard.has(n))
  }

  get isClean(): boolean {
    return this.notes.length > 0 && this.heard.size >= this.notes.length * 0.9
  }
}
