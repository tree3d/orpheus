import type { Instrument, Key, Level, ListedTune, Tune } from './types'

export const BEASTS = ['hare', 'fox', 'heron', 'stag', 'owl', 'tortoise', 'wolf', 'dolphin', 'lynx', 'hedgehog']

export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`

export const noteName = (name: string) => name.replace('#', '♯').replace(/(?<=[A-G])b/, '♭')

export const keyName = (key: Key) => `${noteName(key.tonic)} ${key.mode}`

/** Sharps in the key signature; negative means flats. */
export function signatureOf({ tonic, mode }: Key): number {
  const major = 'FCGDAEB'.indexOf(tonic[0]!) - 1 + (tonic.endsWith('#') ? 7 : tonic.endsWith('b') ? -7 : 0)
  return major - { major: 0, mixolydian: 1, dorian: 2, minor: 3 }[mode]
}

const SHARPS = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B']
const FLATS = ['C', 'D♭', 'D', 'E♭', 'E', 'F', 'G♭', 'G', 'A♭', 'A', 'B♭', 'B']

export const pitchName = (pitch: number, key: Key) => (signatureOf(key) < 0 ? FLATS : SHARPS)[pitch % 12]!

export const chordName = (symbol: string) => symbol.replaceAll('#', '♯').replace(/([A-G])b/g, '$1♭')

/** The open strings in the order players say them: the 1st string comes last. */
export const tuning = (instrument: Instrument) => instrument.string_names.map(noteName).reverse()

export function tuningNote(instrument: Instrument): string {
  const strings = tuning(instrument).map((name, s) => ({ name, pitch: instrument.strings.at(-1 - s)! }))
  const order = strings.map(({ name, pitch }) => `${name}${Math.floor(pitch / 12) - 1}`).join(' ')
  const pairs = instrument.voice.double_course ? ', in pairs' : ''
  // Most tunings only climb, so say so when one doesn't, or a player would tune that string an octave out.
  const [first, second] = strings
  const high = first!.pitch > second!.pitch ? ` High ${first!.name}, above the ${second!.name}.` : ''
  return `Strings ${strings.length} to 1: ${order}${pairs}.${high}`
}

/** The tempo as a player counts it: dotted beats in 6/8, quarters otherwise. */
export function felt(tune: Pick<Tune, 'metre' | 'tempo'>): number {
  const compound = tune.metre[1] === 8 && tune.metre[0] % 3 === 0
  return Math.round(compound ? tune.tempo / 1.5 : tune.tempo)
}

export function originName(tune: Tune): string {
  switch (tune.origin.kind) {
    case 'traditional':
      return 'Starter tune'
    case 'sketch':
      return `Sketch ${tune.origin.seed}`
    case 'yue2':
      return 'Planned by YuE2'
    case 'written':
      return 'Yours'
  }
}

/** What progress is kept for: an instrument, or its intermediate level by itself. */
export const playerOf = (instrument: Instrument, level: Level) => (level === 'intermediate' ? `${instrument.id}-intermediate` : instrument.id)

export function laidBars(tune: ListedTune): number {
  return Object.values(tune.progress.best).filter((pace) => pace >= 100).length
}
