import { html, nothing, type PropertyValues, type TemplateResult } from 'lit'

import { layout } from './data.js'
import type { ChartDeck } from './deck.js'
import { skeleton } from './forms.js'
import { icon } from './glyph.js'
import { darkColors, lightColors, lookAt, type UiColors } from './look.js'
import { menuButton, type Entry } from './menu.js'
import { DeckPart, textButton } from './part.js'
import { openChartSettings } from './settings.js'
import { scales, symbolButton, type ChartHost } from './toolbar.js'

/**
 * The `<nalgo-chart-deck>` element: a chart with all its controls. It fills the space it gets, from
 * the width of a small phone to a wide screen. Before it saves a picture of the chart it fires
 * `image` with the file in `detail`; an app that takes it calls `preventDefault`.
 */
export class ChartDeckElement extends DeckPart {
  static override properties = {
    theme: { reflect: true },
    colors: { attribute: false },
    fullScreen: { attribute: false },
  }

  /** `dark` or `light`; by the setting of the reader's system when null. */
  declare theme: 'dark' | 'light' | null
  /** Colors of the controls in place of the theme's. */
  declare colors: UiColors | null
  /** Whether a button lets the chart fill the window. */
  declare fullScreen: boolean

  #rail = true
  #full = false
  #width = 0
  #height = 0
  readonly #light = matchMedia('(prefers-color-scheme: light)')
  readonly #room = new ResizeObserver(([entry]) => {
    const before = [this.#phone, this.#small]
    this.#width = entry?.contentRect.width ?? 0
    this.#height = entry?.contentRect.height ?? 0
    if (before[0] !== this.#phone || before[1] !== this.#small) this.requestUpdate()
  })
  readonly #scheme = (): void => this.requestUpdate()

  constructor() {
    super()
    this.theme = null
    this.colors = null
    this.fullScreen = true
    // A key goes to the deck before the chart takes it
    this.addEventListener('keydown', (event) => this.#key(event), { capture: true })
  }

  override connectedCallback(): void {
    super.connectedCallback()
    this.#light.addEventListener('change', this.#scheme)
    this.#width = this.clientWidth
    this.#height = this.clientHeight
    this.#room.observe(this)
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#light.removeEventListener('change', this.#scheme)
    this.#room.disconnect()
    this.#fill(false)
  }

  get #phone(): boolean {
    return this.deck?.touch === true && this.#width < layout.phone
  }

  // The order bar would take the room of the chart itself, as with four charts on a phone
  get #small(): boolean {
    return this.#width < layout.ordersWide || this.#height < layout.ordersHigh
  }

  protected override willUpdate(changed: PropertyValues): void {
    const light = this.theme ? this.theme === 'light' : this.#light.matches
    if (this.deck) this.deck.colors = this.colors ?? (light ? lightColors : darkColors)
    super.willUpdate(changed)
  }

  protected override updated(): void {
    const place = this.renderRoot.querySelector('.drawn')
    if (place && this.deck && this.deck.element.parentNode !== place) {
      place.replaceChildren(this.deck.element)
    }
  }

  // In the browser's top layer, so nothing of the page is over it or holds it in
  #fill(on: boolean): void {
    if (on === this.#full) return
    this.#full = on
    this.popover = on ? 'manual' : null
    if (on) this.showPopover()
    this.requestUpdate()
  }

  #key(event: KeyboardEvent): void {
    const { deck } = this
    if (!deck || event.isComposing || event.ctrlKey || event.metaKey) return
    const path = event.composedPath()
    const onChart = path.includes(deck.element)
    const { altKey: alt, shiftKey: shift } = event
    if (event.code === 'Escape' && !alt && !shift) {
      // A dialog or a menu closes itself
      const over = path.some((one) => one instanceof Element && one.matches('dialog, .menu'))
      if (over || (deck.escape() && onChart) || !this.#full) return
      this.#fill(false)
      event.stopPropagation()
      return
    }
    if (!onChart || alt === shift) return
    const scale = (mode: 'percent' | 'log'): void =>
      deck.change({ scale: deck.setup.scale === mode ? 'linear' : mode })
    if (alt && event.code === 'KeyI') this.#invert(deck)
    else if (alt && event.code === 'KeyP') scale('percent')
    else if (alt && event.code === 'KeyL') scale('log')
    else if (shift && event.code === 'KeyB' && deck.trades) deck.arm('buy')
    else if (shift && event.code === 'KeyS' && deck.trades) deck.arm('sell')
    else return
    event.preventDefault()
    event.stopPropagation()
  }

  #invert(deck: ChartDeck): void {
    deck.restyle('axis.inverted', lookAt(deck.setup.look, 'axis.inverted') !== true)
  }

  async #save(deck: ChartDeck): Promise<void> {
    try {
      const file = await deck.chart?.image()
      if (!file) return
      const init = { detail: file, cancelable: true }
      if (!this.dispatchEvent(new CustomEvent('image', init))) return
      const link = document.createElement('a')
      link.href = URL.createObjectURL(file)
      link.download = `${deck.symbol.label}-${deck.setup.timeframe}.png`
      link.click()
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000)
    } catch (error) {
      deck.report(error)
    }
  }

  protected override view(deck: ChartDeck): TemplateResult {
    const phone = this.#phone
    const draws = deck.has('drawings')
    const host: ChartHost = {
      railOpen: this.#rail,
      fullScreen: this.#full,
      saveImage: () => void this.#save(deck),
    }
    if (this.fullScreen) host.toggleFullScreen = () => this.#fill(!this.#full)
    if (!phone) {
      host.toggleRail = () => {
        this.#rail = !this.#rail
        this.requestUpdate()
      }
    }
    return html`<div class="frame">
      ${
        phone
          ? html`<div>${symbolButton(this, deck)}</div>`
          : html`<nalgo-chart-toolbar .deck=${deck} .host=${host}></nalgo-chart-toolbar>`
      }
      <nalgo-chart-notes .deck=${deck}></nalgo-chart-notes>
      <div class="middle">
        ${
          draws && !phone && this.#rail
            ? html`<nalgo-chart-rail .deck=${deck}></nalgo-chart-rail>`
            : nothing
        }
        ${this.#chart(deck, phone)}
      </div>
      ${
        deck.shows('trading') && !this.#small
          ? html`<nalgo-chart-orders .deck=${deck}></nalgo-chart-orders>`
          : nothing
      }
      ${
        phone
          ? html`<nalgo-chart-phone-tools .deck=${deck} .host=${host}></nalgo-chart-phone-tools>`
          : nothing
      }
    </div>`
  }

  #chart(deck: ChartDeck, phone: boolean): TemplateResult {
    const vacant = deck.phase === 'empty' || deck.phase === 'failed'
    const { waiting } = deck
    const left = deck.setup.look.axis.left
    const corner = (): Entry[] => [
      ...scales(deck),
      null,
      {
        text: this.word('look.axis.inverted'),
        run: () => this.#invert(deck),
        checked: deck.setup.look.axis.inverted,
      },
      { text: this.word('scale.reset'), run: () => deck.chart?.resetView() },
      { text: this.word('scale.more'), run: () => void openChartSettings(this, 'scale') },
    ]
    return html`<div class="chart ${phone ? 'small-screen' : ''}">
      <div class="drawn" ?inert=${vacant || waiting}></div>
      ${
        waiting
          ? html`<div class="cover">${skeleton(this.word('chart.loading'))}</div>`
          : vacant
            ? this.#vacancy(deck)
            : html`${
                  deck.selected
                    ? html`<nalgo-chart-drawing-bar .deck=${deck}></nalgo-chart-drawing-bar>`
                    : nothing
                }
                <nalgo-chart-pattern .deck=${deck}></nalgo-chart-pattern>
                ${
                  deck.touch
                    ? nothing
                    : html`<div class="corner ${left ? 'left' : ''}">
                        ${menuButton(this.word('scale.options'), corner, icon('scale', 14))}
                      </div>`
                }`
      }
      <nalgo-chart-status .deck=${deck}></nalgo-chart-status>
    </div>`
  }

  #vacancy(deck: ChartDeck): TemplateResult {
    const failed = deck.phase === 'failed'
    const { timeframe } = deck.setup
    return html`<div class="cover vacancy">
      <h2 role="status">
        ${
          failed
            ? this.word('chart.error')
            : this.word('chart.empty', { symbol: deck.symbol.label, timeframe })
        }
      </h2>
      <p class="muted">${this.word(failed ? 'chart.error.hint' : 'chart.empty.hint')}</p>
      ${textButton(this.word('chart.retry'), () => deck.retry())}
    </div>`
  }
}
