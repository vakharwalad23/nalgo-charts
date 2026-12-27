import type { Drawing, DrawingChange, DrawingStyle, DrawingTool } from 'nalgo-charts'

import { toolGroups } from './data.js'
import { DeckCore } from './deck_core.js'

/** Longest text a drawing holds. */
export const MAX_DRAWING_TEXT = 120

/** A change of a drawing's look; null goes back to the default. */
export type StyleChange = { [K in keyof DrawingStyle]?: DrawingStyle[K] | null }

const LINES: readonly string[] = toolGroups[0].tools

/** The drawing tools of a deck. */
export abstract class DeckDrawings extends DeckCore {
  /** The tool in hand; null for the pointer. */
  tool: DrawingTool | null = null
  #text: string | null = null

  /** Whether every drawing is locked in place. */
  get allLocked(): boolean {
    return this.drawings.length > 0 && this.drawings.every(({ locked }) => locked === true)
  }

  /** Takes a tool in hand, or puts it away with null; `text` goes on the drawing it places. */
  pickTool(tool: DrawingTool | null, text?: string): void {
    if (!this.chart) return
    this.#text = tool === null ? null : (text ?? null)
    if (tool !== null) {
      this.chart.drawings.edit({ next: this.styleOf(tool), hidden: false })
      this.hidden = false
    }
    this.chart.drawings.setTool(tool)
    this.tool = tool
    this.changed()
  }

  /** Ends drawing; a path ends where it stands. */
  finishDrawing(): void {
    if (this.tool === 'path') this.chart?.pressKey('Enter')
    this.pickTool(null)
  }

  /** The look a new drawing of a tool starts with; plain lines are 2 pixels wide. */
  styleOf(tool: DrawingTool): DrawingStyle {
    return this.setup.styles[tool] ?? (LINES.includes(tool) ? { width: 2 } : {})
  }

  /** Changes the look of the selected drawing, and of the next ones of its tool. */
  styleDrawing(change: StyleChange): void {
    if (!this.selected) return
    const { id, tool, style: now } = this.selected
    const style = Object.fromEntries(
      Object.entries({ ...now, ...change }).filter(([, value]) => value !== null),
    ) as DrawingStyle
    this.chart?.drawings.edit({ id, style })
    this.change({ styles: { ...this.setup.styles, [tool]: style } })
  }

  /** Changes the selected drawing: its text, whether it is locked, or what `do` names. */
  editDrawing(change: Pick<DrawingChange, 'text' | 'locked' | 'do'>): void {
    if (this.selected) this.chart?.drawings.edit({ id: this.selected.id, ...change })
  }

  /** Hides every drawing, or shows them again. */
  toggleHidden(): void {
    this.hidden = !this.hidden
    this.chart?.drawings.edit({ hidden: this.hidden })
    this.changed()
  }

  /** Locks every drawing in place, or frees them. */
  toggleLocked(): void {
    this.chart?.drawings.edit({ locked: !this.allLocked })
  }

  /** Takes back the last change. */
  undo(): void {
    this.chart?.undo()
  }

  /** Makes the last undone change again. */
  redo(): void {
    this.chart?.redo()
  }

  /** Keeps a copy of the selected drawing. */
  copyDrawing(): void {
    this.chart?.drawings.copy()
  }

  /** Puts the copy on the chart. */
  pasteDrawing(): void {
    if (this.chart?.drawings.paste()) this.stateChanged()
  }

  /** Takes off every drawing that is not locked, as one step of undo. */
  clearDrawings(): void {
    this.chart?.drawings.edit({ do: 'delete' })
  }

  /** Adds the lines of the picked chart pattern as drawings. */
  copyPattern(): void {
    if (this.chart?.patterns.copyToDrawings()) this.stateChanged()
  }

  /** Lets go of the picked chart pattern. */
  clearPattern(): void {
    this.chart?.patterns.clear()
    this.pattern = null
    this.changed()
  }

  /** Forgets the tool in hand, which the engine has let go of already. */
  protected dropTool(): void {
    this.tool = null
    this.#text = null
  }

  protected stateChanged(): void {
    const before = new Set(this.drawings.map(({ id }) => id))
    this.readState()
    const placed = this.drawings.find(({ id }: Drawing) => !before.has(id))
    if (placed && placed.tool === this.tool) {
      // The engine puts a tool away once its drawing is placed
      const text = this.#text
      this.dropTool()
      if (text !== null) this.chart?.drawings.edit({ id: placed.id, text })
    }
    this.changed()
  }
}
