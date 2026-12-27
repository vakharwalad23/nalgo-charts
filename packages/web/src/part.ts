// What the calls of every plugin share. A build may leave plugins out; the calls of one that is not
// there do nothing. What an app hands over is kept on this side too, since a new timeframe starts the
// module's chart over.

import type { ChartCalls } from './calls.js'
import type { Engine } from './engine.js'
import type { Bars } from './options.js'

/** What a plugin needs of its chart. */
export interface PluginHost {
  readonly engine: Engine
  readonly timeframe: string
  /** Asks for a frame. */
  redraw(): void
  /** Acts on the bits a call answered with. */
  respond(flags: number): void
  /** Hands out the events that wait. */
  deliver(): void
  /** Fills the number input with bars and returns their count. */
  bars(bars: Bars): number
}

export abstract class Part {
  protected readonly host: PluginHost

  constructor(host: PluginHost) {
    this.host = host
  }

  protected get x(): ChartCalls {
    return this.host.engine.x
  }

  protected get h(): number {
    return this.host.engine.h
  }

  protected text(value: string): number {
    return this.host.engine.text(value)
  }

  // Asks for a frame when a call answered that it changed something
  protected changed(answer: number | undefined): boolean {
    if (!answer) return false
    this.host.redraw()
    return true
  }

  /** Hands over again what the app gave before the chart started over. */
  resend(): void {}
}

// Tabs and line breaks part the fields of a text input
export const cell = (text: string): string => text.replace(/[\t\r\n]+/g, ' ')
