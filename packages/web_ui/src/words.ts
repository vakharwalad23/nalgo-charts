import { englishWords } from './data.js'

/** The key of a text of the controls. */
export type WordKey = keyof typeof englishWords

/** Texts by key; one left out stays English. `{name}` stands for a value. */
export type WordTable = Readonly<Partial<Record<WordKey, string>> & Record<string, string>>

/** The texts of the controls: English, with those of the app over it. */
export class ChartWords {
  constructor(
    /** The app's own texts. Its `indicator.<id>` and `pattern.kind.<kind>` name what the engine names. */
    readonly own: WordTable = {},
  ) {}

  /** The text of a key with its values filled in. */
  get(key: WordKey, values: Readonly<Record<string, string | number>> = {}): string {
    const text: string = this.own[key] ?? englishWords[key]
    return text.replace(/\{(\w+)\}/g, (slot, name: string) => String(values[name] ?? slot))
  }
}
