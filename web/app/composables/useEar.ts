import { audioClock } from './usePlayer'

const BINS = 8192

/** The microphone, as a stream of spectra. */
export function useEar() {
  const state = reactive({ open: false, error: '' })
  let stream: MediaStream | null = null
  let source: MediaStreamAudioSourceNode | null = null
  let analyser: AnalyserNode | null = null
  let decibels = new Float32Array(BINS / 2)

  async function open(): Promise<boolean> {
    state.error = ''
    if (!navigator.mediaDevices) {
      state.error = 'This browser only allows the microphone on localhost or HTTPS.'
      return false
    }
    try {
      // Voice clean-up would treat a ringing string as noise and remove it.
      stream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
      })
    } catch (e) {
      const refused = e instanceof DOMException && e.name === 'NotAllowedError'
      state.error = refused ? 'The browser blocked the microphone. Allow it in the address bar, then try again.' : 'No microphone was found.'
      return false
    }
    const ctx = audioClock()
    await ctx.resume()
    analyser = ctx.createAnalyser()
    analyser.fftSize = BINS
    analyser.smoothingTimeConstant = 0
    decibels = new Float32Array(analyser.frequencyBinCount)
    source = ctx.createMediaStreamSource(stream)
    source.connect(analyser)
    state.open = true
    return true
  }

  function close() {
    source?.disconnect()
    stream?.getTracks().forEach((track) => track.stop())
    source = analyser = stream = null
    state.open = false
  }

  /** Null when the room is quiet. */
  function spectrum(): Float32Array | null {
    if (!analyser) return null
    analyser.getFloatFrequencyData(decibels)
    let loudest = -Infinity
    for (const d of decibels) if (d > loudest) loudest = d
    if (loudest < -72) return null
    return decibels.map((d) => 10 ** (d / 20))
  }

  onScopeDispose(close)
  return { state, open, close, spectrum, hertzPerBin: () => audioClock().sampleRate / BINS }
}
