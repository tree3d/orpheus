import { describe, expect, it } from 'vitest'
import { Listener, frequencyOf, hears } from '~/utils/hearing'

const RATE = 44100
const SIZE = 8192

/** A plucked string, roughly: overtones that fade, the higher the faster. */
function pluck(out: Float32Array, pitch: number, start: number, loud = 1) {
  const f = frequencyOf(pitch)
  for (let i = Math.floor(start * RATE); i < out.length; i++) {
    const t = i / RATE - start
    for (let h = 1; h <= 6; h++) out[i]! += (loud / h) * Math.sin(2 * Math.PI * f * h * t) * Math.exp(-t * (1.2 + h * 0.6))
  }
}

function spectrum(sound: Float32Array, end: number): Float32Array {
  const from = Math.floor(end * RATE) - SIZE
  const re = new Float64Array(SIZE)
  const im = new Float64Array(SIZE)
  for (let i = 0; i < SIZE; i++) {
    const window = 0.42 - 0.5 * Math.cos((2 * Math.PI * i) / SIZE) + 0.08 * Math.cos((4 * Math.PI * i) / SIZE)
    re[i] = (sound[from + i] ?? 0) * window
  }
  for (let i = 1, j = 0; i < SIZE; i++) {
    let bit = SIZE >> 1
    for (; j & bit; bit >>= 1) j ^= bit
    j ^= bit
    if (i < j) [re[i], re[j]] = [re[j]!, re[i]!]
  }
  for (let len = 2; len <= SIZE; len <<= 1) {
    for (let i = 0; i < SIZE; i += len) {
      for (let k = 0; k < len / 2; k++) {
        const a = (-2 * Math.PI * k) / len
        const [x, y] = [i + k, i + k + len / 2]
        const tr = re[y]! * Math.cos(a) - im[y]! * Math.sin(a)
        const ti = re[y]! * Math.sin(a) + im[y]! * Math.cos(a)
        ;[re[y], im[y]] = [re[x]! - tr, im[x]! - ti]
        re[x]! += tr
        im[x]! += ti
      }
    }
  }
  return Float32Array.from({ length: SIZE / 2 }, (_, i) => Math.hypot(re[i]!, im[i]!) / SIZE)
}

const PER_BIN = RATE / SIZE
const tune = [57, 60, 64, 65, 64, 60, 59, 57].map((pitch, index) => ({ index, at: index, dur: 1, pitch }))

/** Plays `pitches` one a half second, and listens for the tune. */
function perform(pitches: (number | null)[]) {
  const sound = new Float32Array(RATE * 5)
  pitches.forEach((p, i) => p && pluck(sound, p, 0.3 + i * 0.5))
  const listener = new Listener(tune, PER_BIN, { early: 0.2, late: 0.4 })
  for (let t = 0.3; t < 4.6; t += 0.04) listener.hear({ at: (t - 0.3) / 0.5, spectrum: spectrum(sound, t) })
  return listener
}

describe('hearing', () => {
  it('finds a note under the ringing of its neighbour', () => {
    const sound = new Float32Array(RATE * 2)
    pluck(sound, 64, 0, 1)
    pluck(sound, 65, 0.6, 0.8)
    expect(hears(spectrum(sound, 0.95), PER_BIN, 65, [64])).toBe(true)
    expect(hears(spectrum(sound, 0.55), PER_BIN, 65, [64])).toBe(false)
  })

  it('passes a tune played right', () => {
    const listener = perform(tune.map((n) => n.pitch))
    expect(listener.missed()).toEqual([])
    expect(listener.isClean).toBe(true)
  })

  it('hears the melody over the chords that go with it', () => {
    // A neighbour of the melody rings all the way through, as an open string does.
    const sound = new Float32Array(RATE * 5)
    tune.forEach((n, i) => pluck(sound, n.pitch, 0.3 + i * 0.5))
    const chords = [0, 4].flatMap((at) => [45, 62].map((pitch) => ({ index: 0, at, dur: 4, pitch })))
    chords.forEach((n) => pluck(sound, n.pitch, 0.3 + n.at * 0.5, 0.7))
    const listener = new Listener(tune, PER_BIN, { early: 0.2, late: 0.4 }, chords)
    for (let t = 0.3; t < 4.6; t += 0.04) listener.hear({ at: (t - 0.3) / 0.5, spectrum: spectrum(sound, t) })
    expect(listener.isClean).toBe(true)
  })

  it('names the notes that were left out or wrong', () => {
    const listener = perform([57, 60, null, 65, 64, 62, 59, 57])
    expect(listener.missed().map((n) => n.index)).toEqual([2, 5])
    expect(listener.isClean).toBe(false)
  })

  it('hears nothing in silence', () => {
    expect(perform([]).heard.size).toBe(0)
  })
})
