import { describe, expect, it } from 'vitest'
import type { Instrument } from '~/utils/types'
import { tuning, tuningNote } from '~/utils/words'
import guitar from '../../server/instruments/classical-guitar.json'
import mandolin from '../../server/instruments/mandolin.json'
import octaveMandolin from '../../server/instruments/octave-mandolin.json'
import ukulele from '../../server/instruments/ukulele.json'

const say = (i: Instrument) => [tuning(i).join(' '), tuningNote(i)]

describe('tuning', () => {
  it('names the strings the way players do', () => {
    expect(say(octaveMandolin)).toEqual(['G D A E', 'Strings 4 to 1: G2 D3 A3 E4, in pairs.'])
    expect(say(mandolin)).toEqual(['G D A E', 'Strings 4 to 1: G3 D4 A4 E5, in pairs.'])
    expect(say(guitar)).toEqual(['E A D G B E', 'Strings 6 to 1: E2 A2 D3 G3 B3 E4.'])
    expect(say(ukulele)).toEqual(['G C E A', 'Strings 4 to 1: G4 C4 E4 A4. High G, above the C.'])
  })
})
