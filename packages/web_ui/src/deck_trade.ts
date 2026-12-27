import type { ChartEvents, TradeLine } from 'nalgo-charts'

import { DeckIndicators } from './deck_indicators.js'
import type { ChartOrder, Side } from './source.js'

const DRAFT = 'nalgo-draft'

/** Trading from a deck: it asks the app to send orders and never sends one itself. */
export abstract class DeckTrading extends DeckIndicators {
  /** The side the next press on the chart prices; null for none. */
  armed: Side | null = null
  /** The order waiting on the chart for the reader to send it. */
  draft: ChartOrder | null = null

  #lines: readonly TradeLine[] = []

  /** The app's own order and position lines; the reader's draft stays beside them. */
  get lines(): readonly TradeLine[] {
    return this.#lines
  }

  set lines(next: readonly TradeLine[]) {
    this.#lines = next
    this.sendLines()
  }

  /** Lets the next press on the chart price an order, or stops that. */
  arm(side: Side | null): void {
    this.armed = side === this.armed ? null : side
    this.chart?.trading.clickTrade(this.armed)
    this.changed()
  }

  /** Asks the app for an order at market. */
  orderNow(side: Side): void {
    const { symbol } = this
    const { quantity } = this.setup
    this.#send({ symbol, side, kind: 'market', quantity, price: null })
  }

  #send(order: ChartOrder): void {
    this.options.onOrder?.(order)
  }

  #put(order: ChartOrder | null): void {
    this.draft = order
    this.sendLines()
    this.changed()
  }

  protected sendLines(): void {
    const { draft } = this
    const own: TradeLine[] =
      draft?.price && draft.kind !== 'market'
        ? [
            {
              id: DRAFT,
              kind: 'draft-entry',
              price: draft.price,
              label: this.words.get(`trade.draft.${draft.side}.${draft.kind}`, {
                quantity: draft.quantity,
              }),
              tone: 'draft',
              status: 'draft',
              draggable: true,
              buttons: ['send', 'discard'],
            },
          ]
        : []
    this.chart?.trading.setLines([...this.#lines, ...own])
  }

  #priced(side: Side, price: string, kind?: 'limit' | 'stop-limit'): ChartOrder {
    const last = this.price
    const beyond = last !== null && (side === 'buy' ? Number(price) > last : Number(price) < last)
    return {
      symbol: this.symbol,
      side,
      kind: kind ?? (beyond ? 'stop-limit' : 'limit'),
      quantity: this.setup.quantity,
      price,
    }
  }

  /** Takes a press while an order is being priced. */
  protected tradeAt({ side, price, order_type }: ChartEvents['tradeAt']): void {
    this.arm(null)
    const order = this.#priced(side, price, order_type)
    if (this.setup.one_click) this.#send(order)
    else this.#put(order)
  }

  /** Takes a drop of the draft; false for a line of the app. */
  protected draftDropped({ id, to, problem }: ChartEvents['lineDropped']): boolean {
    if (id !== DRAFT) return false
    if (problem !== null) {
      this.notify('trade.refused')
      this.sendLines()
    } else if (this.draft) {
      this.#put(this.#priced(this.draft.side, to))
    }
    return true
  }

  /** Takes a button of the draft; false for a line of the app. */
  protected draftButton({ id, button }: ChartEvents['lineButton']): boolean {
    if (id !== DRAFT) return false
    const now = this.draft
    this.#put(null)
    if (now && button === 'send') this.#send(now)
    return true
  }
}
