import { html, type TemplateResult } from 'lit'
import { live } from 'lit/directives/live.js'

import type { ChartDeck } from './deck.js'
import { confirm } from './dialog.js'
import { DeckPart, textButton } from './part.js'
import { isQuantity } from './setup.js'
import type { Side } from './source.js'

const SIDES = ['sell', 'buy'] as const satisfies readonly Side[]

/** Buys and sells from the chart. Each order goes to the app as an event. */
export class OrderBar extends DeckPart {
  // What the reader types, while it is no quantity yet
  #typed: string | null = null

  #type(deck: ChartDeck, text: string): void {
    const right = isQuantity(text.trim())
    this.#typed = right ? null : text
    if (right) deck.change({ quantity: text.trim() })
    this.requestUpdate()
  }

  async #market(deck: ChartDeck, side: Side): Promise<void> {
    const { quantity, one_click: sure } = deck.setup
    const heading = this.word(`trade.confirm.${side}`, { quantity, symbol: deck.symbol.label })
    const question = {
      heading,
      effect: this.word('trade.confirm.effect'),
      yes: this.word('trade.send'),
      kind: side === 'buy' ? 'up' : 'down',
    } as const
    if (sure || (await confirm(this, question))) deck.orderNow(side)
  }

  protected override view(deck: ChartDeck): TemplateResult {
    const wrong = this.#typed !== null
    const open = deck.phase === 'ready' && !deck.replaying && !wrong
    const { quantity, one_click: oneClick } = deck.setup
    return html`<div class="wrap orders" role="toolbar" aria-label=${this.word('trade')}>
      ${SIDES.map((side) =>
        textButton(this.word(`trade.${side}`), open ? () => void this.#market(deck, side) : null, {
          label: this.word(`trade.${side}.market`),
          kind: side === 'buy' ? 'up' : 'down',
        }),
      )}
      <input
        type="text"
        class="quantity number"
        inputmode="decimal"
        autocomplete="off"
        aria-label=${this.word('trade.quantity')}
        aria-invalid=${wrong}
        aria-description=${wrong ? this.word('trade.quantity.error') : ''}
        title=${this.word(wrong ? 'trade.quantity.error' : 'trade.quantity')}
        .value=${live(this.#typed ?? quantity)}
        @input=${(event: Event) =>
          this.#type(deck, (event.currentTarget as HTMLInputElement).value)}
      />
      ${SIDES.map((side) =>
        textButton(this.word(`trade.${side}.price`), open ? () => deck.arm(side) : null, {
          picture: 'price',
          pressed: deck.armed === side,
        }),
      )}
      ${textButton(this.word('trade.oneclick'), () => deck.change({ one_click: !oneClick }), {
        picture: oneClick ? 'check' : undefined,
        pressed: oneClick,
      })}
    </div>`
  }
}
