import { html, nothing } from 'lit'

import type { ChartDeck } from './deck.js'
import { DeckDialog, openDialog, type DialogPage } from './dialog.js'
import { field } from './forms.js'
import type { DeckPart } from './part.js'
import type { ChartSymbol } from './source.js'

// Quiet time after the last letter before the search asks
const TYPING = 200

/** Finds a symbol. */
export class SymbolDialog extends DeckDialog<ChartSymbol> {
  heading = ''
  #text = ''
  #found: readonly ChartSymbol[] | null = null
  #failed = false
  #turn = 0
  #wait: ReturnType<typeof setTimeout> | undefined

  override connectedCallback(): void {
    super.connectedCallback()
    void this.#ask()
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    clearTimeout(this.#wait)
    this.#turn++
  }

  #type(text: string): void {
    this.#text = text
    clearTimeout(this.#wait)
    this.#wait = setTimeout(() => void this.#ask(), TYPING)
  }

  async #ask(): Promise<void> {
    const turn = ++this.#turn
    let found: readonly ChartSymbol[] | undefined
    try {
      found = await this.deck?.source.search?.(this.#text.trim())
    } catch (error) {
      this.deck?.report(error)
    }
    // An answer to an older text would replace the newer one
    if (turn !== this.#turn) return
    this.#failed = found === undefined
    this.#found = found ?? this.#found
    this.requestUpdate()
  }

  protected override page(_deck: ChartDeck): DialogPage {
    const found = this.#found
    const note = this.#failed
      ? this.word('symbol.failed')
      : found?.length === 0
        ? this.word('symbol.none')
        : ''
    return {
      title: this.heading,
      width: 440,
      shape: 'half',
      body: html`<div class="stack">
        ${field(this.word('symbol.query'), this.#text, (text) => this.#type(text), {
          search: true,
          focus: true,
          enter: () => {
            if (found?.[0]) this.close(found[0])
          },
        })}
        <p class="muted" role="status" ?hidden=${note === ''}>${note}</p>
        <div>
          ${found?.map(
            (one) =>
              html`<button type="button" class="color" @click=${() => this.close(one)}>
                <span class="strong">${one.label}</span>
                ${one.name ? html`<span class="grow cut small muted">${one.name}</span>` : nothing}
              </button>`,
          )}
        </div>
      </div>`,
    }
  }
}

/** Finds a symbol and shows it. */
export const openSymbols = async (from: DeckPart): Promise<void> => {
  const heading = from.deck?.words.get('symbol.title') ?? ''
  const picked = await openDialog(from, Object.assign(new SymbolDialog(), { heading }))
  if (picked) from.deck?.open(picked)
}

/** Finds a symbol and compares it with the one on show. */
export const openCompare = async (from: DeckPart): Promise<void> => {
  const heading = from.deck?.words.get('compare.title') ?? ''
  const picked = await openDialog(from, Object.assign(new SymbolDialog(), { heading }))
  if (picked) from.deck?.compare(picked)
}
