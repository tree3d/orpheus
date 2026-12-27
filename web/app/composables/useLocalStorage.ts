/** A setting this browser remembers. */
export function useLocalStorage<T>(key: string, initial: T): Ref<T> {
  const value = ref(initial) as Ref<T>
  try {
    const saved = localStorage.getItem(key)
    if (saved !== null) value.value = JSON.parse(saved)
  } catch {
    // Private windows and damaged values: start from the default.
  }
  watch(
    value,
    (next) => {
      try {
        localStorage.setItem(key, JSON.stringify(next))
      } catch {
        // Not being able to remember a setting is no reason to stop.
      }
    },
    { deep: true },
  )
  return value
}
