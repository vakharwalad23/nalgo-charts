import { ConfirmDialog } from './dialog.js'
import { DrawingBar, DrawingRail, TextDialog, ToolSheet } from './drawing.js'
import { ColorDialog } from './forms.js'
import { IndicatorsDialog } from './indicators.js'
import { OrderBar } from './orders.js'
import { PatternCard, PatternDialog } from './patterns.js'
import { SettingsDialog } from './settings.js'
import { ChartNotes, ChartStatus } from './status.js'
import { SymbolDialog } from './symbols.js'
import { ChartToolbar, PhoneTools } from './toolbar.js'
import { ChartDeckElement } from './view.js'

const ELEMENTS = {
  'nalgo-chart-deck': ChartDeckElement,
  'nalgo-chart-toolbar': ChartToolbar,
  'nalgo-chart-phone-tools': PhoneTools,
  'nalgo-chart-rail': DrawingRail,
  'nalgo-chart-drawing-bar': DrawingBar,
  'nalgo-chart-notes': ChartNotes,
  'nalgo-chart-status': ChartStatus,
  'nalgo-chart-pattern': PatternCard,
  'nalgo-chart-orders': OrderBar,
  'nalgo-chart-confirm-dialog': ConfirmDialog,
  'nalgo-chart-text-dialog': TextDialog,
  'nalgo-chart-tool-sheet': ToolSheet,
  'nalgo-chart-color-dialog': ColorDialog,
  'nalgo-chart-symbol-dialog': SymbolDialog,
  'nalgo-chart-pattern-dialog': PatternDialog,
  'nalgo-chart-settings-dialog': SettingsDialog,
  'nalgo-chart-indicators-dialog': IndicatorsDialog,
} as const

/** Defines the elements, once for a page: `<nalgo-chart-deck>` and the parts it is made of. */
export const defineChartUi = (): void => {
  for (const [name, element] of Object.entries(ELEMENTS)) {
    if (!customElements.get(name)) customElements.define(name, element)
  }
}

declare global {
  interface HTMLElementTagNameMap {
    'nalgo-chart-deck': ChartDeckElement
    'nalgo-chart-toolbar': ChartToolbar
    'nalgo-chart-rail': DrawingRail
    'nalgo-chart-drawing-bar': DrawingBar
    'nalgo-chart-notes': ChartNotes
    'nalgo-chart-status': ChartStatus
    'nalgo-chart-pattern': PatternCard
    'nalgo-chart-orders': OrderBar
  }
}
