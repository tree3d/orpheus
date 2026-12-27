import type { Extras, Instrument } from '~/utils/types'
import { api } from '~/utils/api'

/** Things that don't change while the app is open, fetched once. */
export function useInstruments() {
  const instruments = useState<Instrument[]>('instruments', () => [])
  const chosen = useLocalStorage('orpheus-instrument', 'octave-mandolin')
  const instrument = computed(() => instruments.value.find((i) => i.id === chosen.value) ?? instruments.value[0] ?? null)
  const ready = instruments.value.length ? Promise.resolve() : api.instruments().then((all) => void (instruments.value = all))
  return { instruments, instrument, chosen, ready }
}

export function useExtras() {
  const extras = useState<Extras | null>('extras', () => null)
  // YuE2 may be installed while the page is open, so ask again each time until it is ready.
  if (!extras.value?.yue2.ready) api.extras().then((e) => (extras.value = e), () => {})
  return extras
}
