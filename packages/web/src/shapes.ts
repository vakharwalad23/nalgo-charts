import type { Anchor } from './events.js'
import type { Dash } from './look.js'
import { Part } from './part.js'

/** A shape an app places by time and price. */
export interface Shape {
  /** Up to 64 bytes. */
  id: string
  kind: 'line' | 'area' | 'rect' | 'circle' | 'label'
  /** Two or more for a line, three or more for an area, two corners, one center or one place. */
  points: readonly Anchor[]
  color?: string
  width?: number
  dash?: Dash
  fill?: string
  /** The radius of a circle or of a box's corners. */
  radius?: number
  text?: string
  text_color?: string
  text_size?: number
  align?: 'left' | 'center' | 'right'
  /** Puts it under the bars. */
  below?: boolean
  drag?: 'none' | 'both' | 'time' | 'price'
  /** `false` lets the pointer look through it. */
  hit?: boolean
}

/** Shapes of the app's own. */
export class Shapes extends Part {
  readonly #shapes = new Map<string, Shape>()

  /** Shows shapes in place of the present ones; how many could be read. */
  set(shapes: readonly Shape[]): number {
    this.#shapes.clear()
    for (const shape of shapes) this.#shapes.set(shape.id, shape)
    const kept = this.x.nalgo_chart_set_shapes?.(this.h, this.text(JSON.stringify(shapes)))
    this.host.redraw()
    return kept ?? 0
  }

  /** Adds a shape or changes the one of its id; false when it does not read. */
  put(shape: Shape): boolean {
    const taken = this.x.nalgo_chart_put_shape?.(this.h, this.text(JSON.stringify(shape)))
    if (taken) this.#shapes.set(shape.id, shape)
    return this.changed(taken)
  }

  remove(id: string): boolean {
    this.#shapes.delete(id)
    return this.changed(this.x.nalgo_chart_remove_shape?.(this.h, this.text(id)))
  }

  /** Keeps where a drag left a shape. */
  moved(id: string, points: readonly Anchor[]): void {
    const shape = this.#shapes.get(id)
    if (shape) this.#shapes.set(id, { ...shape, points })
  }

  override resend(): void {
    if (this.#shapes.size > 0) this.set([...this.#shapes.values()])
  }
}
