/** Where a chart keeps what its reader set up. An app can put its own server behind it. */
export interface ChartStorage {
  /** The text kept under a key; null when there is none. */
  read(key: string): Promise<string | null>
  /** Keeps a text under a key. */
  write(key: string, text: string): Promise<void>
}

/** Forgets everything when the page closes. */
export class MemoryChartStorage implements ChartStorage {
  readonly #kept = new Map<string, string>()

  async read(key: string): Promise<string | null> {
    return this.#kept.get(key) ?? null
  }

  async write(key: string, text: string): Promise<void> {
    this.#kept.set(key, text)
  }
}

/** Keeps everything in the local storage of the browser. */
export class LocalChartStorage implements ChartStorage {
  async read(key: string): Promise<string | null> {
    return localStorage.getItem(key)
  }

  async write(key: string, text: string): Promise<void> {
    localStorage.setItem(key, text)
  }
}

/** Quiet time after the last change before it is saved, in milliseconds. */
export const SAVE_DELAY = 1000

/** Writes documents a while after their last change, and reads back what is not written yet. */
export class Saver {
  readonly #storage: ChartStorage
  readonly #failed: (error: unknown) => void
  readonly #latest = new Map<string, string>()
  readonly #waiting = new Set<string>()
  #timer: ReturnType<typeof setTimeout> | undefined

  constructor(storage: ChartStorage, failed: (error: unknown) => void) {
    this.#storage = storage
    this.#failed = failed
  }

  async read(key: string): Promise<unknown> {
    const text = this.#latest.get(key) ?? (await this.#storage.read(key))
    try {
      return text === null ? null : (JSON.parse(text) as unknown)
    } catch {
      // A document cut short or written by something else reads as none
      return null
    }
  }

  write(key: string, document: unknown): void {
    const text = JSON.stringify(document)
    if (this.#latest.get(key) === text) return
    this.#latest.set(key, text)
    this.#waiting.add(key)
    clearTimeout(this.#timer)
    this.#timer = setTimeout(() => this.flush(), SAVE_DELAY)
  }

  /** Writes what waits now, all of it before this returns if the storage does. */
  flush(): void {
    clearTimeout(this.#timer)
    for (const key of this.#waiting) {
      this.#storage.write(key, this.#latest.get(key) ?? '').catch(this.#failed)
    }
    this.#waiting.clear()
  }
}
