import type { Dash } from './look.js'
import { Part } from './part.js'

/** A tool, by the name a stored drawing carries. */
export type DrawingTool =
  | 'segment'
  | 'rayLine'
  | 'straightLine'
  | 'horizontalStraightLine'
  | 'horizontalRayLine'
  | 'verticalStraightLine'
  | 'parallelStraightLine'
  | 'priceChannelLine'
  | 'fibonacciLine'
  | 'fibonacciExtension'
  | 'andrewsPitchfork'
  | 'gannFan'
  | 'gannBox'
  | 'elliottImpulse'
  | 'elliottCorrection'
  | 'elliottTriangle'
  | 'elliottDoubleCombo'
  | 'elliottTripleCombo'
  | 'rect'
  | 'ellipse'
  | 'triangle'
  | 'path'
  | 'brush'
  | 'arrow'
  | 'arrowUp'
  | 'arrowDown'
  | 'text'
  | 'callout'
  | 'measure'
  | 'priceRange'
  | 'dateRange'
  | 'anchoredVwap'
  | 'longPosition'
  | 'shortPosition'

/** A drawing's own look; what is left out follows its tool. */
export interface DrawingStyle {
  /** `#rrggbb` or `#rrggbbaa`. */
  color?: string
  /** 1 to 6 pixels. */
  width?: number
  dash?: Dash
  fill?: boolean
  labels?: boolean
}

/** A drawing as it is stored. */
export interface Drawing {
  id: string
  tool: DrawingTool
  points: { timestamp: number; value: number }[]
  text?: string
  style?: DrawingStyle
  locked?: boolean
}

/** A change to drawings; every field that is there is done. */
export interface DrawingChange {
  /** The look new drawings take. */
  next?: DrawingStyle
  /** Hides or shows them all. */
  hidden?: boolean
  add?: readonly Drawing[]
  /** Ids to take off. */
  remove?: readonly string[]
  /** The drawing the fields below are for. */
  id?: string
  style?: DrawingStyle
  text?: string
  /** Without an `id`, for every drawing. */
  locked?: boolean
  /** `delete` without an `id` takes off every drawing that is not locked. */
  do?: 'delete' | 'duplicate' | 'front' | 'back'
}

/** Drawing tools. */
export class Drawings extends Part {
  /** The drawings on the chart. */
  all(): Drawing[] {
    if (!this.x.nalgo_chart_drawings) return []
    this.x.nalgo_chart_drawings(this.h)
    return JSON.parse(this.host.engine.out() || '[]') as Drawing[]
  }

  /** Shows stored drawings in place of the present ones; how many could be read. */
  set(drawings: readonly Drawing[]): number {
    const kept = this.x.nalgo_chart_set_drawings?.(this.h, this.text(JSON.stringify(drawings)))
    this.host.redraw()
    return kept ?? 0
  }

  /** Picks the tool the next presses draw with; null stops drawing. */
  setTool(tool: DrawingTool | null): void {
    this.x.nalgo_chart_set_tool?.(this.h, this.text(tool ?? ''))
    this.host.redraw()
  }

  /** Changes drawings. */
  edit(change: DrawingChange): void {
    const flags = this.x.nalgo_chart_edit_drawings?.(this.h, this.text(JSON.stringify(change)))
    this.host.respond(flags ?? 0)
  }

  /** Keeps a copy of the selected drawing; false when none is selected. */
  copy(): boolean {
    return this.x.nalgo_chart_copy_drawing?.(this.h) === 1
  }

  /** Adds the copied drawing 5 bars later; false when there is none. */
  paste(): boolean {
    return this.changed(this.x.nalgo_chart_paste_drawing?.(this.h))
  }
}
