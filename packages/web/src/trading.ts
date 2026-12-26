import { decimal } from './options.js'
import { Part } from './part.js'

/** An order, a position or a draft at its price. */
export interface TradeLine {
  id: string
  kind:
    | 'order'
    | 'bracket-entry'
    | 'bracket-stop'
    | 'bracket-target'
    | 'position'
    | 'trigger-stop'
    | 'trigger-target'
    | 'draft-entry'
    | 'draft-stop'
    | 'draft-target'
  price: number | string
  label: string
  tone: 'buy' | 'sell' | 'stop' | 'target' | 'position' | 'draft'
  draggable: boolean
  /** Why it cannot be moved. */
  lock_reason?: string
  status: 'confirmed' | 'sending' | 'draft'
  buttons?: readonly ('cancel' | 'exit' | 'reverse' | 'add-exits' | 'send' | 'discard')[]
  /** Lines of one order share a group. */
  group?: string
}

/** An arrow at a trade that happened. */
export interface TradeMark {
  time: number
  price: number
  side: 'buy' | 'sell'
  label?: string
}

/** Order lines, trading with a click, and trade marks. What a reader does arrives as events. */
export class Trading extends Part {
  #lines: readonly TradeLine[] = []
  #marks: readonly TradeMark[] = []
  #follow = false
  #side: 'buy' | 'sell' | null = null

  /** Shows lines in place of the present ones; false, with nothing changed, when one is wrong. */
  setLines(lines: readonly TradeLine[]): boolean {
    const written = lines.map((line) => ({ ...line, price: decimal(line.price) }))
    const taken = this.x.nalgo_chart_set_lines?.(this.h, this.text(JSON.stringify(written)))
    if (taken) this.#lines = lines
    return this.changed(taken)
  }

  /** Shows marks in place of the present ones; how many could be read. */
  setMarks(marks: readonly TradeMark[]): number {
    this.#marks = marks
    const kept = this.x.nalgo_chart_set_trade_marks?.(this.h, this.text(JSON.stringify(marks)))
    this.host.redraw()
    return kept ?? 0
  }

  /** Whether the stop loss and target of a group follow their entry when it is dragged. */
  followExits(on: boolean): void {
    this.#follow = on
    this.x.nalgo_chart_set_follow_exits?.(this.h, on ? 1 : 0)
  }

  /** Lets a click ask for a trade on a side; null for off. */
  clickTrade(side: 'buy' | 'sell' | null): void {
    this.#side = side
    this.x.nalgo_chart_set_click_trade?.(this.h, side === 'buy' ? 1 : side === 'sell' ? 2 : 0)
    this.host.redraw()
  }

  override resend(): void {
    if (this.#lines.length > 0) this.setLines(this.#lines)
    if (this.#marks.length > 0) this.setMarks(this.#marks)
    if (this.#follow) this.followExits(true)
    if (this.#side) this.clickTrade(this.#side)
  }
}
