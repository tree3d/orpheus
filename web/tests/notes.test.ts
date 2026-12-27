import { describe, expect, it } from 'vitest'
import { chordsOfBar, place, setChords } from '~/utils/notes'
import type { Tune } from '~/utils/types'

const tune = { metre: [4, 4], chords: [{ at: '0', dur: '8', symbol: 'Am' }] } as unknown as Tune

describe('editing', () => {
  it('trims what a new note lands on', () => {
    const notes = [
      { at: 0, dur: 96, pitch: 60 },
      { at: 96, dur: 96, pitch: 62 },
    ]
    expect(place(notes, { at: 48, dur: 96, pitch: 64 })).toEqual([
      { at: 0, dur: 48, pitch: 60 },
      { at: 48, dur: 96, pitch: 64 },
      { at: 144, dur: 48, pitch: 62 },
    ])
    expect(place(notes, { at: 0, dur: 192, pitch: 64 })).toHaveLength(1)
  })

  it('cuts a long chord around the bar that changes', () => {
    const chords = setChords(tune, 1, 'D G')
    expect(chords).toEqual([
      { at: '0', dur: '4', symbol: 'Am' },
      { at: '4', dur: '2', symbol: 'D' },
      { at: '6', dur: '2', symbol: 'G' },
    ])
    expect(chordsOfBar({ ...tune, chords }, 1)).toBe('D G')
    expect(setChords(tune, 0, '')).toEqual([{ at: '4', dur: '4', symbol: 'Am' }])
  })
})
