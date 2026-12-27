import { html, nothing, type TemplateResult } from 'lit'

import { typeGlyphs } from './data.js'
import type { ChartDeck } from './deck.js'
import { clearDrawings, factsOf, ToolSheet, turnMagnet, useTool } from './drawing.js'
import { openDialog } from './dialog.js'
import { glyph, icon } from './glyph.js'
import { openIndicators } from './indicators.js'
import { menuButton, type Entry } from './menu.js'
import { DeckPart, iconButton } from './part.js'
import { openPatternSettings } from './patterns.js'
import { openChartSettings } from './settings.js'
import { CHART_TYPES, MAX_COMPARED, PARTS, SCALES, type ChartPart } from './setup.js'
import { openCompare, openSymbols } from './symbols.js'

/** What stands around a chart does this for its toolbar; an action left out has no button. */
export interface ChartHost {
  /** Whether the drawing rail is open. */
  railOpen?: boolean
  toggleRail?: () => void
  /** Whether the chart fills the window. */
  fullScreen?: boolean
  toggleFullScreen?: () => void
  /** Saves a picture of the chart. */
  saveImage?: () => void
}

// Under this width the less used tools move into the menu, in pixels
const NARROW = 760

const timeframes = (deck: ChartDeck): Entry[] =>
  deck.timeframes.map((timeframe) => ({
    text: timeframe,
    run: () => deck.change({ timeframe }),
    checked: timeframe === deck.setup.timeframe,
  }))

const types = (deck: ChartDeck): Entry[] =>
  CHART_TYPES.filter((type) => type !== 'renko' || deck.has('renko')).map((type) => ({
    text: deck.words.get(`type.${type}`),
    run: () => deck.change({ type }),
    checked: type === deck.setup.type,
    picture: glyph(typeGlyphs[type], 18),
  }))

/** The menu of price scales. */
export const scales = (deck: ChartDeck): Entry[] =>
  SCALES.map((scale) => ({
    text: deck.words.get(`scale.${scale}`),
    run: () => deck.change({ scale }),
    checked: scale === deck.setup.scale,
  }))

const more = (part: DeckPart, deck: ChartDeck, host: ChartHost, narrow: boolean): Entry[] => {
  const { words } = deck
  const full = host.fullScreen ? 'tools.fullscreen.leave' : 'tools.fullscreen'
  const entries: Entry[] = []
  if (narrow) {
    entries.push({ text: words.get('tools.latest'), run: () => deck.chart?.resetView() })
    if (host.saveImage) entries.push({ text: words.get('tools.image'), run: host.saveImage })
    if (host.toggleFullScreen) entries.push({ text: words.get(full), run: host.toggleFullScreen })
    if (deck.has('drawings')) {
      entries.push({ text: words.get('tools.undo'), run: () => deck.undo() })
      entries.push({ text: words.get('tools.redo'), run: () => deck.redo() })
    }
    if (deck.has('compare') && deck.source.search) {
      entries.push({
        text: words.get('tools.compare'),
        run: () => void openCompare(part),
        disabled: deck.setup.compared.length >= MAX_COMPARED,
      })
    }
    if (deck.has('replay')) {
      entries.push({ text: words.get('tools.replay'), run: () => deck.pickReplay() })
    }
    entries.push(null)
  }
  for (const one of Object.keys(PARTS) as ChartPart[]) {
    if (!deck.offers(one)) continue
    entries.push({
      text: words.get(`show.${one}`),
      run: () => deck.toggle(one),
      checked: deck.shows(one),
      disabled: !deck.allows(one),
    })
  }
  if (deck.offers('patterns')) {
    entries.push({
      text: words.get('pattern.settings'),
      run: () => void openPatternSettings(part),
      disabled: !deck.allows('patterns'),
    })
  }
  if (deck.has('alerts')) {
    entries.push(null, { text: words.get('tools.alert'), run: () => deck.addAlert() })
    for (const { id, price } of deck.alerts) {
      entries.push({
        text: words.get('alert.remove', { price }),
        run: () => deck.removeAlert(id),
      })
    }
  }
  return entries
}

/** The symbol on show; it opens the search when the app has one. */
export const symbolButton = (part: DeckPart, deck: ChartDeck): TemplateResult => {
  const { label } = deck.symbol
  if (!deck.source.search) return html`<span class="strong symbol">${label}</span>`
  const name = deck.words.get('symbol.change', { symbol: label })
  return html`<button
    type="button"
    class="strong"
    title=${name}
    aria-label=${name}
    @click=${() => openSymbols(part)}
  >
    ${label}
  </button>`
}

const typeButton = (
  deck: ChartDeck,
  face: (picture: TemplateResult) => unknown,
  square: boolean,
) => {
  const { type } = deck.setup
  const label = deck.words.get('type.now', { type: deck.words.get(`type.${type}`) })
  const picture = glyph(typeGlyphs[type], square ? 18 : 20)
  return menuButton(label, () => types(deck), face(picture), { square, face: square ? '' : 'face' })
}

const counted = (picture: TemplateResult, count: number): TemplateResult =>
  html`${picture}${count > 0 ? html`<span class="tiny number">${count}</span>` : nothing}`

/** The tools over a chart. On a narrow one the less used ones move into its menu. */
export class ChartToolbar extends DeckPart {
  static override properties = { host: { attribute: false } }

  declare host: ChartHost
  #narrow = false
  readonly #room = new ResizeObserver(([entry]) => {
    const narrow = (entry?.contentRect.width ?? NARROW) < NARROW
    if (narrow === this.#narrow) return
    this.#narrow = narrow
    this.requestUpdate()
  })

  constructor() {
    super()
    this.host = {}
  }

  override connectedCallback(): void {
    super.connectedCallback()
    this.#room.observe(this)
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#room.disconnect()
  }

  protected override view(deck: ChartDeck): TemplateResult {
    const { host } = this
    const { setup } = deck
    const narrow = this.#narrow
    const ready = deck.phase === 'ready'
    const count = setup.indicators.length
    const indicators = this.word('indicators.count', { count })
    return html`<div class="bar" role="toolbar" aria-label=${this.word('chart.tools')}>
      <div class="tools grow scroll">
        ${symbolButton(this, deck)}
        ${
          narrow
            ? menuButton(
                this.word('timeframe.change', { timeframe: setup.timeframe }),
                () => timeframes(deck),
                setup.timeframe,
                { square: false },
              )
            : html`<div class="tools" role="group" aria-label=${this.word('timeframe')}>
                ${deck.timeframes.map(
                  (timeframe) =>
                    html`<button
                      type="button"
                      class="strong small muted"
                      aria-pressed=${timeframe === setup.timeframe}
                      @click=${() => deck.change({ timeframe })}
                    >
                      ${timeframe}
                    </button>`,
                )}
              </div>`
        }
        ${typeButton(deck, (picture) => picture, true)}
        ${
          deck.has('indicators')
            ? html`<button
                type="button"
                class="square"
                title=${indicators}
                aria-label=${indicators}
                @click=${() => openIndicators(this)}
              >
                ${counted(icon('indicators'), count)}
              </button>`
            : nothing
        }
        ${
          host.toggleRail && deck.has('drawings')
            ? iconButton(
                'draw',
                this.word(host.railOpen ? 'tools.drawings.hide' : 'tools.drawings.show'),
                host.toggleRail,
                host.railOpen === true,
              )
            : nothing
        }
        ${narrow ? nothing : this.#wide(deck, ready)}
      </div>
      ${
        narrow
          ? nothing
          : html`${iconButton(
              'latest',
              this.word('tools.latest'),
              ready ? () => deck.chart?.resetView() : null,
            )}
            ${
              host.saveImage
                ? iconButton('image', this.word('tools.image'), ready ? host.saveImage : null)
                : nothing
            }
            ${
              host.toggleFullScreen
                ? iconButton(
                    host.fullScreen ? 'small' : 'full',
                    this.word(host.fullScreen ? 'tools.fullscreen.leave' : 'tools.fullscreen'),
                    host.toggleFullScreen,
                  )
                : nothing
            }`
      }
      ${iconButton('settings', this.word('tools.settings'), () => void openChartSettings(this))}
      ${menuButton(this.word('tools.more'), () => more(this, deck, host, narrow), icon('more'), {
        disabled: !ready,
      })}
    </div>`
  }

  #wide(deck: ChartDeck, ready: boolean): unknown {
    const room = deck.setup.compared.length < MAX_COMPARED
    return [
      deck.has('compare') && deck.source.search
        ? iconButton(
            'compare',
            room ? this.word('tools.compare') : this.word('compare.limit', { count: MAX_COMPARED }),
            room ? () => void openCompare(this) : null,
          )
        : nothing,
      deck.has('replay')
        ? iconButton(
            'replay',
            this.word('tools.replay'),
            ready ? () => deck.pickReplay() : null,
            deck.picking || deck.replaying,
          )
        : nothing,
      deck.has('drawings')
        ? [
            iconButton('undo', this.word('tools.undo'), () => deck.undo()),
            iconButton('redo', this.word('tools.redo'), () => deck.redo()),
          ]
        : nothing,
    ]
  }
}

/** The tools of a phone under its chart: those of the chart, or of drawing while that is on. */
export class PhoneTools extends DeckPart {
  static override properties = { host: { attribute: false } }

  declare host: ChartHost
  #drawing = false

  constructor() {
    super()
    this.host = {}
  }

  #draw(on: boolean): void {
    this.#drawing = on
    this.requestUpdate()
  }

  protected override view(deck: ChartDeck): TemplateResult {
    const drawing = this.#drawing && deck.has('drawings')
    const label = this.word(drawing ? 'draw.tools' : 'chart.tools')
    return html`<div class="phone" role="toolbar" aria-label=${label}>
      ${drawing ? this.#drawings(deck) : this.#chart(deck)}
    </div>`
  }

  #face(name: string, picture: unknown): TemplateResult {
    return html`<span class="picture strong">${picture}</span><span class="tiny cut">${name}</span>`
  }

  #button(label: string, name: string, picture: unknown, press: () => void, on = false) {
    return html`<button
      type="button"
      class="face ${on ? 'on' : ''}"
      aria-label=${label}
      @click=${press}
    >
      ${this.#face(name, picture)}
    </button>`
  }

  #chart(deck: ChartDeck): unknown[] {
    const { setup } = deck
    const count = setup.indicators.length
    return [
      menuButton(
        this.word('timeframe.change', { timeframe: setup.timeframe }),
        () => timeframes(deck),
        this.#face(this.word('row.interval'), setup.timeframe),
        { square: false, face: 'face' },
      ),
      typeButton(deck, (picture) => this.#face(this.word('row.type'), picture), false),
      deck.has('indicators')
        ? this.#button(
            this.word('indicators.count', { count }),
            this.word('row.indicators'),
            counted(icon('indicators', 20), count),
            () => void openIndicators(this),
          )
        : nothing,
      deck.has('drawings')
        ? this.#button(
            this.word('tools.drawings.show'),
            this.word('row.drawing'),
            icon('draw', 20),
            () => this.#draw(true),
          )
        : nothing,
      this.#button(
        this.word('tools.settings'),
        this.word('row.settings'),
        icon('settings', 20),
        () => void openChartSettings(this),
      ),
      menuButton(
        this.word('tools.more'),
        () => more(this, deck, this.host, true),
        this.#face(this.word('more'), icon('more', 20)),
        { square: false, face: 'face' },
      ),
    ]
  }

  async #pick(): Promise<void> {
    const tool = await openDialog(this, new ToolSheet())
    if (tool) await useTool(this, tool)
  }

  #drawings(deck: ChartDeck): unknown[] {
    const { tool, selected } = deck
    const { magnet } = deck.setup
    const next = turnMagnet(deck)
    const none = deck.drawings.length === 0
    const entries = (): Entry[] => [
      {
        text: this.word(deck.hidden ? 'draw.show' : 'draw.hide'),
        run: () => deck.toggleHidden(),
        disabled: none,
      },
      {
        text: this.word(deck.allLocked ? 'draw.unlock' : 'draw.lock'),
        run: () => deck.toggleLocked(),
        disabled: none,
      },
      null,
      { text: this.word('draw.copy'), run: () => deck.copyDrawing(), disabled: !selected },
      { text: this.word('draw.paste'), run: () => deck.pasteDrawing() },
      {
        text: this.word('draw.delete'),
        run: () => deck.editDrawing({ do: 'delete' }),
        disabled: !selected || selected.locked === true,
      },
      null,
      { text: this.word('draw.clear'), run: () => void clearDrawings(this), disabled: none },
    ]
    const done = (): void => {
      deck.finishDrawing()
      this.#draw(false)
    }
    return [
      this.#button(
        tool
          ? this.word('draw.pick.again', { tool: this.word(`tool.${tool}`) })
          : this.word('draw.pick'),
        this.word('row.tools'),
        tool ? glyph(factsOf(tool).glyph, 20) : icon('draw', 20),
        () => void this.#pick(),
        tool !== null,
      ),
      this.#button(this.word('tools.undo'), this.word('tools.undo'), icon('undo', 20), () =>
        deck.undo(),
      ),
      this.#button(this.word('tools.redo'), this.word('tools.redo'), icon('redo', 20), () =>
        deck.redo(),
      ),
      this.#button(
        next.label,
        this.word('row.magnet'),
        this.word(`magnet.${magnet}.short`),
        next.press,
        magnet !== 'off',
      ),
      menuButton(this.word('draw.more'), entries, this.#face(this.word('more'), icon('more', 20)), {
        square: false,
        face: 'face',
      }),
      this.#button(this.word('row.done.hint'), this.word('row.done'), icon('check', 20), done),
    ]
  }
}
