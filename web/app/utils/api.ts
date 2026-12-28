import type { Band, Change, Extras, Hand, Instrument, Key, Level, ListedTune, Progress, Room, StemName, Take, Tune } from './types'

/** The server writes its errors for people, so pages can show `message` as it is. */
export class ServerError extends Error {}

async function call(method: string, path: string, body?: unknown, signal?: AbortSignal): Promise<Response> {
  let res: Response
  try {
    res = await fetch(`/api${path}`, {
      method,
      signal,
      headers: body === undefined ? undefined : { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch (e) {
    if (signal?.aborted) throw e
    throw new ServerError("The Orpheus server isn't answering. Is it running?")
  }
  if (res.ok) return res
  const answer = await res.json().catch(() => null)
  throw new ServerError(answer?.error ?? "The Orpheus server isn't answering. Is it running?")
}

const json = async <T>(method: string, path: string, body?: unknown): Promise<T> => (await call(method, path, body)).json()

export interface OnInstrument {
  tune: Tune
  instrument: string
  hand: Hand
  level?: Level
  /** A recorded background that takes the place of the plain backing. */
  background?: string
}

export const api = {
  extras: () => json<Extras>('GET', '/extras'),
  instruments: () => json<Instrument[]>('GET', '/instruments'),

  tunes: () => json<ListedTune[]>('GET', '/tunes'),
  tune: (id: string) => json<Tune>('GET', `/tunes/${id}`),
  keep: (tune: Tune) => json<Tune>('POST', '/tunes', tune),
  save: (tune: Tune) => json<Tune>('PUT', `/tunes/${tune.id}`, tune),
  remove: (id: string) => call('DELETE', `/tunes/${id}`),

  progress: (id: string, instrument: string) => json<Progress>('GET', `/tunes/${id}/progress/${instrument}`),
  recordPass: (id: string, instrument: string, pass: { bars: number[]; pace: number; clean: boolean; missed: number[] }) =>
    json<Progress>('POST', `/tunes/${id}/progress/${instrument}`, pass),

  readAbc: (abc: string) => json<Tune>('POST', '/read-abc', { abc }),
  sketch: (brief: { style: string; dance: string; key: Key; busy: number; contrast: number; seed: number; count: number; instrument: string }) => json<Tune[]>('POST', '/sketch', brief),
  plan: (prompt: string, seed: number) => json<Tune>('POST', '/plan', { prompt, seed }),
  arrange: (tune: Tune, change: Change) => json<Tune>('POST', '/arrange', { tune, change }),

  room: (on: OnInstrument) => json<Room>('POST', '/room', on),
  stem: async ({ background, ...on }: OnInstrument, stem: StemName, pace: number, signal?: AbortSignal) =>
    // Only the backing depends on the background. Saying so for the others would have them made again.
    (await call('POST', '/stem', { ...on, stem, pace, background: stem === 'backing' ? background : undefined }, signal)).arrayBuffer(),
  file: async (on: OnInstrument, format: 'mid' | 'abc' | 'ly' | 'pdf') => (await call('POST', `/export/${format}`, on)).blob(),

  takes: (id: string) => json<Take[]>('GET', `/tunes/${id}/takes`),
  record: (id: string, ask: { instrument: string; mood: string; seed: number; level?: Level; background?: Band }) => json<Take>('POST', `/tunes/${id}/takes`, ask),
  judge: (id: string, take: string, kept: boolean | null) => json<Take>('PATCH', `/tunes/${id}/takes/${take}`, { kept }),
  removeTake: (id: string, take: string) => call('DELETE', `/tunes/${id}/takes/${take}`),
  takeSound: (id: string, take: string) => `/api/tunes/${id}/takes/${take}/sound`,
}

export const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e))
