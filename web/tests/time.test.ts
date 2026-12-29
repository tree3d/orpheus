import { describe, expect, it } from 'vitest'
import { signatureOf } from '~/utils/words'
import { playedRange } from '~/utils/range'
import { rowsOf } from '~/composables/useBars'
import { fromTicks, loudness, toNumber, toTicks } from '~/utils/time'

describe('time', () => {
  it('goes to ticks and back without loss', () => {
    for (const time of ['0', '1', '3/2', '1/3', '7/12', '1/96']) expect(fromTicks(toTicks(time))).toBe(time)
    expect(toNumber('3/2')).toBe(1.5)
  })
  it('swells from one mark to the next, and drops at once where the mark says so', () => {
    const tune = { metre: [4, 4] as [number, number], sections: [{ name: 'A', bars: 3, times: 1, endings: 0 }] }
    const loud = loudness({ ...tune, dynamics: [{ at: '0', mark: 'pp', to: 'ff' }, { at: '8', mark: 'pp' }] })
    expect([0, 4, 8, 11].map(loud)).toEqual([0, 0.5, 0, 0])
    expect(loudness(tune)(5)).toBe(1)
  })
})

describe('picked bars', () => {
  const order = [0, 1, 2, 0, 1, 3, 4]
  it('plays the first time through', () => {
    expect(playedRange(order, { from: 1, to: 2 })).toEqual({ from: 1, to: 3 })
    expect(playedRange(order, null)).toEqual({ from: 0, to: 7 })
  })
  it('takes the repeat when a second ending is picked', () => {
    expect(playedRange(order, { from: 0, to: 3 })).toEqual({ from: 0, to: 6 })
    expect(playedRange(order, { from: 3, to: 4 })).toEqual({ from: 5, to: 7 })
  })
})

describe('key signatures', () => {
  it('counts sharps and flats', () => {
    const key = (tonic: string, mode: 'major' | 'minor' | 'dorian' | 'mixolydian') => signatureOf({ tonic, mode })
    expect([key('C', 'major'), key('A', 'minor'), key('E', 'dorian'), key('Bb', 'minor'), key('F#', 'minor'), key('D', 'mixolydian')]).toEqual([0, 0, 2, -5, 3, 1])
  })
})

describe('lines of bars', () => {
  const starts = (...at: number[]) => Array.from({ length: 11 }, (_, i) => ({ first_in_section: at.includes(i) }))
  it('starts a new line for every section', () => {
    expect(rowsOf(starts(0, 5), 4)).toEqual([[0, 1, 2, 3], [4], [5, 6, 7, 8], [9, 10]])
  })
  it('keeps an opening upbeat with the bars it leads into', () => {
    expect(rowsOf(starts(0, 1), 4)[0]).toEqual([0, 1, 2, 3])
    expect(rowsOf(starts(0, 1), 1)[0]).toEqual([0])
  })
})
