// The shapes the Rust server speaks. Times are exact fractions of a quarter note, written "3/2".

export type Fraction = string
export type Mode = 'major' | 'minor' | 'dorian' | 'mixolydian'
export type Hand = 'free' | 'home'
/** The melody alone, or with a bass and easy chords under it. */
export type Level = 'basic' | 'intermediate'
export type StemName = 'melody' | 'harmony' | 'backing' | 'click'

export interface Key {
  tonic: string
  mode: Mode
}

export interface Note {
  at: Fraction
  dur: Fraction
  pitch: number
}

export interface ChordAt {
  at: Fraction
  dur: Fraction
  symbol: string
}

export type Loudness = 'pp' | 'p' | 'mp' | 'mf' | 'f' | 'ff'

/** How loud to play from a moment on, and where that swells or fades to by the next mark. */
export interface Dynamic {
  at: Fraction
  mark: Loudness
  to?: Loudness
}

export interface Section {
  name: string
  bars: number
  times: number
  endings: number
}

export type Origin =
  | { kind: 'traditional' }
  | { kind: 'written' }
  | { kind: 'sketch'; seed: number }
  | { kind: 'yue2'; prompt: string; seed: number }

export interface Tune {
  id: string
  title: string
  beast: string
  origin: Origin
  metre: [number, number]
  tempo: number
  key: Key
  sections: Section[]
  melody: Note[]
  harmony: Note[]
  chords: ChordAt[]
  /** Missing for a tune that is played evenly. */
  dynamics?: Dynamic[]
  updated: number
}

export interface Progress {
  best: Record<string, number>
  missed: Record<string, number>
  passes: number
}

export interface ListedTune extends Tune {
  bar_count: number
  progress: Progress
}

export interface Instrument {
  id: string
  name: string
  /** Open strings as they sound, string 1 first. */
  strings: number[]
  string_names: string[]
  /** `double_course`: the strings come in pairs. */
  voice: { double_course: boolean }
}

export interface Place {
  string: number
  fret: number
  finger: number
  position: number
}

export interface EngravedEvent {
  at: Fraction
  dur: Fraction
  value: number
  dots: number
  triplet: number | null
  note: {
    index: number
    spelled: { letter: string; alter: number; octave: number }
    tied: boolean
    place: Place
  } | null
}

export interface LowEvent {
  at: Fraction
  value: number
  dots: number
  triplet: number | null
  /** Lowest first. Empty for a rest. */
  notes: { spelled: { letter: string; alter: number; octave: number }; place: Place }[]
  tied: boolean
  index: number | null
}

/** Notes plucked together under the melody. */
export interface Under {
  at: Fraction
  dur: Fraction
  notes: { pitch: number; place: Place; rings: Fraction }[]
}

export interface EngravedBar {
  section: number
  first_in_section: boolean
  repeat_start: boolean
  repeat_end: boolean
  ending: 1 | 2 | null
  events: EngravedEvent[]
  /** The lower voice. */
  under: LowEvent[]
  chords: { at: number; symbol: string }[]
  dynamics: { at: number; mark: Loudness; to: Loudness | null }[]
  /** Pieces of hairpins, and how far each is open at either end, from 0 to 1. */
  swells: { from: number; to: number; open: [number, number] }[]
}

export interface PlayedNote {
  index: number
  at: number
  dur: number
  pitch: number
}

export interface Room {
  tune: Tune
  fit: { semitones: number; folded: number }
  places: Place[]
  under: Under[]
  bars: EngravedBar[]
  shapes: Record<string, (number | null)[]>
  playing: { bar_length: number; beat: number; bars: number[]; notes: PlayedNote[]; under: PlayedNote[] }
  hard_bars: { bar: number; reason: string }[]
}

/** Who plays a background. `own` is whatever the player describes. */
export type Band = 'session' | 'strings' | 'cafe' | 'night' | 'film' | 'own'

export interface Take {
  id: string
  instrument: string
  style: string
  seed: number
  /** Set when this is a background to practise over instead of the tune itself. */
  background: Band | null
  level: Level
  mood: string
  tune: Tune
  created: number
  status: { state: 'recording' } | { state: 'ready' } | { state: 'failed'; reason: string }
  kept: boolean | null
  report: {
    seconds: number
    checks: { name: string; verdict: 'good' | 'doubtful' | 'bad'; detail: string }[]
    bar_starts: number[]
  } | null
}

export interface Extras {
  yue2: { ready: boolean; detail: string }
  lilypond: boolean
}

export type Change =
  | { kind: 'transpose'; semitones: number }
  | { kind: 'simplify' | 'ornament' | 'harmonise' | 'lilt' }
