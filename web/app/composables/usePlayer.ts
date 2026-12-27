import type { Room, StemName } from '~/utils/types'
import { api, messageOf, type OnInstrument } from '~/utils/api'

const STEMS: StemName[] = ['melody', 'harmony', 'backing', 'click']

export interface Pass {
  /** Played bars, end left out. */
  from: number
  to: number
  pace: number
}

interface RunningPass extends Pass {
  startsAt: number
  endsAt: number
  perQuarter: number
  sources: AudioBufferSourceNode[]
}

let shared: AudioContext | null = null

/** One audio clock for the whole app. Browsers only let it start from a click. */
export function audioClock(): AudioContext {
  shared ??= new AudioContext({ latencyHint: 'interactive' })
  return shared
}

/** A small room: a second of noise dying away. */
function roomSound(ctx: AudioContext): AudioBuffer {
  const length = ctx.sampleRate * 1.1
  const buffer = ctx.createBuffer(2, length, ctx.sampleRate)
  for (let channel = 0; channel < 2; channel++) {
    const data = buffer.getChannelData(channel)
    for (let i = 0; i < length; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / length) ** 3.2
  }
  return buffer
}

/**
 * Plays a tune's stems together. The server renders each stem at the wanted pace on one shared clock, with a bar
 * of lead-in, so playing, looping and muting never drift apart.
 *
 * `mixer` is for a page where parts can be muted: it remembers how they were set. Elsewhere everything is heard.
 */
export function usePlayer({ mixer: hasMixer = false } = {}) {
  const parts = { melody: true, harmony: true, backing: true, click: false }
  const volumes = { melody: 1, harmony: 1, backing: 1, click: 1 }
  const state = reactive({
    playing: false,
    loading: false,
    counting: false,
    error: '',
    pace: 100,
    loop: false,
    countIn: true,
    // Kept while the app is open, so that a muted melody stays muted in the next tune.
    parts: hasMixer ? useState<Record<StemName, boolean>>('parts', () => parts) : parts,
    volumes: hasMixer ? useLocalStorage<Record<StemName, number>>('orpheus-volumes', volumes) : volumes,
  })

  let on: OnInstrument | null = null
  let room: Room['playing'] | null = null
  let buffers = new Map<string, Promise<AudioBuffer>>()
  let aborter = new AbortController()
  let gains: Record<StemName, GainNode> | null = null
  let passes: RunningPass[] = []
  let range = { from: 0, to: 0 }
  let timer = 0
  let request = 0
  let starting: AudioBufferSourceNode[] = []
  const finished = new Set<(pass: Pass) => void>()

  // Ears hear loudness in proportions, so squaring makes the slider feel even.
  const volume = (stem: StemName) => (state.parts[stem] ? state.volumes[stem] ** 2 : 0)

  function mixer() {
    if (gains) return gains
    const ctx = audioClock()
    const out = ctx.createDynamicsCompressor()
    out.threshold.value = -8
    out.connect(ctx.destination)
    const space = ctx.createConvolver()
    space.buffer = roomSound(ctx)
    const wet = ctx.createGain()
    wet.gain.value = 0.1
    space.connect(wet).connect(out)
    gains = Object.fromEntries(
      STEMS.map((stem) => {
        const gain = ctx.createGain()
        gain.gain.value = volume(stem)
        gain.connect(out)
        if (stem !== 'click') gain.connect(space)
        return [stem, gain]
      }),
    ) as Record<StemName, GainNode>
    return gains
  }

  watch(
    () => STEMS.map(volume),
    (volumes) => {
      if (!gains) return
      const now = audioClock().currentTime
      for (const [i, stem] of STEMS.entries()) gains[stem].gain.setTargetAtTime(volumes[i]!, now, 0.02)
    },
  )

  function fetchStem(stem: StemName, pace: number): Promise<AudioBuffer> {
    const key = `${stem} ${pace}`
    let buffer = buffers.get(key)
    if (!buffer) {
      buffer = api.stem(on!, stem, pace / 100, aborter.signal).then((bytes) => audioClock().decodeAudioData(bytes))
      buffer.catch(() => buffers.delete(key))
      buffers.set(key, buffer)
      // Keep the last few tempos; decoded sound is large.
      if (buffers.size > STEMS.length * 3) buffers.delete(buffers.keys().next().value!)
    }
    return buffer
  }

  async function fetchAll(pace: number) {
    const stems = STEMS.filter((s) => s !== 'harmony' || on!.tune.harmony.length > 0)
    const sounds = await Promise.all(stems.map((s) => fetchStem(s, pace)))
    return new Map(stems.map((s, i) => [s, sounds[i]!]))
  }

  let ready: { pace: number; sounds: Map<StemName, AudioBuffer> } | null = null

  function load(next: OnInstrument, playing: Room['playing']) {
    stop()
    aborter.abort()
    aborter = new AbortController()
    buffers = new Map()
    ready = null
    on = next
    room = playing
    range = { from: 0, to: playing.bars.length }
    state.error = ''
  }

  /** Changes what plays the backing. Music that is playing goes on from the same bar with the new one. */
  function setBackground(background: string | undefined) {
    if (!on || on.background === background) return
    on = { ...on, background }
    for (const key of [...buffers.keys()]) if (key.startsWith('backing ')) buffers.delete(key)
    if (state.playing || state.loading) void resume()
  }

  /** Starts again from the bar we are in, without counting in. */
  async function resume() {
    const bar = Math.max(range.from, Math.floor((position() ?? 0) / room!.bar_length))
    const counted = state.countIn
    state.countIn = false
    await play(Math.min(bar, range.to - 1))
    state.countIn = counted
  }

  function startSound(sound: AudioBuffer, to: AudioNode, when: number, offset: number, seconds: number, ring: number) {
    const ctx = audioClock()
    const source = ctx.createBufferSource()
    source.buffer = sound
    const edge = ctx.createGain()
    // Soft edges, so that cutting into a ringing string doesn't click.
    edge.gain.setValueAtTime(0, when)
    edge.gain.linearRampToValueAtTime(1, when + 0.004)
    edge.gain.setValueAtTime(1, when + seconds)
    edge.gain.linearRampToValueAtTime(0, when + seconds + ring)
    source.connect(edge).connect(to)
    source.start(when, offset, seconds + ring)
    return source
  }

  function schedule(startsAt: number, from: number, to: number) {
    const { pace, sounds } = ready!
    const perQuarter = 60 / ((on!.tune.tempo * pace) / 100)
    const bar = room!.bar_length
    const seconds = (to - from) * bar * perQuarter
    const out = mixer()
    const sources = [...sounds].map(([stem, sound]) =>
      startSound(sound, out[stem], startsAt, (from + 1) * bar * perQuarter, seconds, state.loop ? 0.12 : 1.2),
    )
    passes.push({ from, to, pace, startsAt, endsAt: startsAt + seconds, perQuarter, sources })
  }

  function tick() {
    const now = audioClock().currentTime
    while (passes.length && passes[0]!.endsAt <= now) {
      const done = passes.shift()!
      for (const tell of finished) tell({ from: done.from, to: done.to, pace: done.pace })
    }
    const last = passes.at(-1)
    if (!last) {
      // The end of the tune: leave the last note to ring.
      window.clearInterval(timer)
      state.playing = false
      return
    }
    state.counting = now < passes[0]!.startsAt
    if (state.loop && last.endsAt - now < 0.4) schedule(last.endsAt, range.from, range.to)
  }

  async function play(from = range.from) {
    if (!on || !room) return
    stop()
    const mine = ++request
    const ctx = audioClock()
    state.loading = true
    state.error = ''
    try {
      await ctx.resume()
      const pace = state.pace
      const sounds = await fetchAll(pace)
      if (mine !== request) return
      ready = { pace, sounds }
    } catch (e) {
      if (mine === request) state.error = messageOf(e)
      return
    } finally {
      if (mine === request) state.loading = false
    }
    const lead = state.countIn ? room.bar_length * (60 / ((on.tune.tempo * ready.pace) / 100)) : 0
    const now = ctx.currentTime + 0.08
    if (lead) starting = [startSound(ready.sounds.get('click')!, ctx.destination, now, 0, lead - 0.02, 0.01)]
    schedule(now + lead, from, range.to)
    state.playing = true
    state.counting = lead > 0
    timer = window.setInterval(tick, 60)
  }

  function stop() {
    request++
    window.clearInterval(timer)
    for (const source of [...starting, ...passes.flatMap((p) => p.sources)]) {
      try {
        source.stop()
      } catch {
        // It had not started yet.
      }
    }
    starting = []
    passes = []
    state.playing = state.loading = state.counting = false
  }

  /** Where we are, in played quarter notes, or null when silent. Waits at the start during the count-in. */
  function position(): number | null {
    if (!state.playing || !room) return null
    const ctx = audioClock()
    const now = ctx.currentTime - (ctx.outputLatency || 0)
    const pass = passes.find((p) => now < p.endsAt) ?? passes.at(-1)
    return pass ? pass.from * room.bar_length + Math.max(0, now - pass.startsAt) / pass.perQuarter : null
  }

  function setRange(next: { from: number; to: number }) {
    range = next
    if (state.playing) void play()
  }

  /** While looping, a new pace waits for the next time round. Otherwise play goes on from the current bar. */
  async function setPace(pace: number) {
    state.pace = pace
    if (!state.playing || !room) return
    const mine = request
    try {
      const sounds = await fetchAll(pace)
      if (mine !== request || state.pace !== pace) return
      if (state.loop) {
        ready = { pace, sounds }
      } else {
        await resume()
      }
    } catch (e) {
      if (mine === request) state.error = messageOf(e)
    }
  }

  function onPass(tell: (pass: Pass) => void) {
    finished.add(tell)
  }

  onScopeDispose(() => {
    stop()
    aborter.abort()
  })

  return { state, load, play, stop, position, setRange, setPace, setBackground, onPass }
}

export type Player = ReturnType<typeof usePlayer>
