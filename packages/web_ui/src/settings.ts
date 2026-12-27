import { html, nothing, svg, type TemplateResult } from 'lit'

import { defaultLook, paletteColors } from './data.js'
import type { ChartDeck } from './deck.js'
import { DeckDialog, openDialog, type DialogPage } from './dialog.js'
import { check, colorField, select } from './forms.js'
import { icon } from './glyph.js'
import { lookAt, paletteOf, readLook, shownColor, type LookColor, type Palette } from './look.js'
import { textButton, type DeckPart } from './part.js'
import { CHART_TYPES, SCALES } from './setup.js'
import type { WordKey } from './words.js'

const PAGES = ['look', 'candles', 'scale', 'labels', 'grid'] as const

/** A page of the chart settings. */
export type SettingsPage = (typeof PAGES)[number]

const DASHES = ['solid', 'dashed', 'dotted'] as const

// A few candles as a palette draws them: open, close, high and low from the top in percent
const CANDLES = [
  [85, 55, 45, 95],
  [55, 65, 45, 80],
  [65, 30, 20, 70],
  [30, 45, 25, 55],
  [45, 15, 5, 50],
] as const

const candles = (palette: Palette): TemplateResult =>
  html`<svg class="grow" width="100%" height="44" aria-hidden="true">
    ${CANDLES.map(([open, close, high, low], i) => {
      const color = close < open ? palette.up : palette.down
      return svg`<line x1="${i * 20 + 10}%" x2="${i * 20 + 10}%" y1="${high}%" y2="${low}%" stroke=${color}></line>
        <rect x="${i * 20 + 5}%" width="10%" y="${Math.min(open, close)}%" height="${Math.abs(open - close)}%" fill=${color}></rect>`
    })}
  </svg>`

/** The chart settings. Every change shows on the chart behind at once. */
export class SettingsDialog extends DeckDialog {
  shown: SettingsPage = 'look'

  protected override page(deck: ChartDeck): DialogPage {
    const pages = {
      look: () => this.#look(deck),
      candles: () => this.#candles(deck),
      scale: () => this.#scale(deck),
      labels: () => [
        html`<h3>${this.word('settings.axis')}</h3>`,
        this.#switches(deck, 'labels'),
        html`<h3>${this.word('settings.legend')}</h3>`,
        this.#switches(deck, 'legend'),
      ],
      grid: () => [
        this.#switches(deck, 'grid'),
        this.#colors(deck, ['grid']),
        this.#dash(deck, 'settings.grid.line', 'grid.style'),
      ],
    }
    const open = (page: SettingsPage): void => {
      this.shown = page
      this.requestUpdate()
    }
    return {
      title: this.word('settings.title'),
      shape: 'tall',
      light: true,
      body: html`<div class="row scroll">
          ${PAGES.map(
            (page) =>
              html`<button
                type="button"
                class="strong"
                aria-pressed=${page === this.shown}
                @click=${() => open(page)}
              >
                ${this.word(`settings.${page}`)}
              </button>`,
          )}
        </div>
        ${pages[this.shown]()}`,
      actions: textButton(
        this.word('settings.reset'),
        () => deck.change({ look: readLook(null) }),
        { kind: 'quiet' },
      ),
    }
  }

  #switch(deck: ChartDeck, path: string, word: WordKey): TemplateResult {
    return check(this.word(word), lookAt(deck.setup.look, path) === true, (on) =>
      deck.restyle(path, on),
    )
  }

  // A box per switch of a part of the look
  #switches(deck: ChartDeck, part: 'labels' | 'legend' | 'grid'): TemplateResult {
    const names = Object.entries(defaultLook[part]).filter(([, on]) => typeof on === 'boolean')
    return html`<div class="columns">
      ${names.map(([name]) => {
        const path = `${part}.${name}`
        return this.#switch(deck, path, `look.${path}` as WordKey)
      })}
    </div>`
  }

  #colors(deck: ChartDeck, parts: readonly LookColor[]): TemplateResult {
    const { look } = deck.setup
    const palette = paletteOf(look.palette, deck.colors)
    return html`<div class="columns">
      ${parts.map((part) =>
        colorField(
          this,
          this.word(`color.${part}`),
          shownColor(look, part, palette),
          look.colors[part] !== undefined,
          (color) => deck.restyle(`colors.${part}`, color),
        ),
      )}
    </div>`
  }

  #dash(deck: ChartDeck, word: WordKey, path: string): TemplateResult {
    const now = DASHES.find((dash) => dash === lookAt(deck.setup.look, path)) ?? 'solid'
    return select(
      this.word(word),
      DASHES.map((dash) => [dash, this.word(`style.${dash}`)] as const),
      now,
      (dash) => deck.restyle(path, dash),
    )
  }

  #look(deck: ChartDeck): unknown[] {
    const { look } = deck.setup
    const names = ['app', ...Object.keys(paletteColors)] as ('app' | keyof typeof paletteColors)[]
    return [
      html`<h3>${this.word('settings.palette')}</h3>`,
      html`<div class="palettes">
        ${names.map((id) => {
          const palette = paletteOf(id, deck.colors)
          const name = this.word(`palette.${id}`)
          const on = look.palette === id
          return html`<button
            type="button"
            class="palette"
            aria-label=${this.word('settings.palette.pick', { name })}
            aria-pressed=${on}
            @click=${() => deck.restyle('palette', id)}
          >
            <svg class="behind" width="100%" height="100%" aria-hidden="true">
              ${svg`<rect width="100%" height="100%" fill=${palette.background}></rect>
              <text x="10" y="100%" dy="-11" fill=${palette.text}>${name}</text>`}
            </svg>
            ${candles(palette)}
            ${
              on
                ? html`<svg class="ticked" width="16" height="16" aria-hidden="true">
                    ${svg`<g color=${palette.text}>${icon('check')}</g>`}
                  </svg>`
                : nothing
            }
          </button>`
        })}
      </div>`,
      html`<h3>${this.word('settings.colors')}</h3>`,
      this.#colors(deck, ['background', 'text', 'crosshair']),
      Object.keys(look.colors).length > 0
        ? textButton(this.word('settings.colors.reset'), () => deck.restyle('colors', {}), {
            kind: 'quiet',
          })
        : nothing,
      html`<h3>${this.word('settings.crosshair')}</h3>
        <div class="columns">
          ${this.#dash(deck, 'settings.crosshair.line', 'crosshair')}
          ${select(
            this.word('settings.text'),
            ([10, 11, 13] as const).map((size) => [size, this.word(`settings.text.${size}`)]),
            look.text,
            (size) => deck.restyle('text', size),
          )}
          ${this.#switch(deck, 'watermark', 'settings.watermark')}
        </div>`,
    ]
  }

  #candles(deck: ChartDeck): unknown[] {
    const { look, type } = deck.setup
    const types = CHART_TYPES.filter((one) => one !== 'renko' || deck.has('renko'))
    return [
      select(
        this.word('type'),
        types.map((one) => [one, this.word(`type.${one}`)] as const),
        CHART_TYPES.find((one) => one === type) ?? 'candles',
        (next) => deck.change({ type: next }),
      ),
      html`<h3>${this.word('settings.candles')}</h3>`,
      this.#colors(deck, ['up', 'down']),
      html`<div class="columns">
        ${this.#switch(deck, 'borders', 'look.borders')}
        ${this.#switch(deck, 'wicks', 'look.wicks')}
      </div>`,
      look.borders ? this.#colors(deck, ['up_border', 'down_border']) : nothing,
      look.wicks ? this.#colors(deck, ['up_wick', 'down_wick']) : nothing,
      html`<h3>${this.word('settings.volume')}</h3>`,
      this.#colors(deck, ['up_volume', 'down_volume', 'line']),
    ]
  }

  #scale(deck: ChartDeck): unknown[] {
    return [
      html`<div class="columns">
        ${select(
          this.word('scale'),
          SCALES.map((mode) => [mode, this.word(`scale.${mode}`)] as const),
          SCALES.find((mode) => mode === deck.setup.scale) ?? 'linear',
          (scale) => deck.change({ scale }),
        )}
        ${select(
          this.word('settings.side'),
          [
            [false, this.word('settings.side.right')],
            [true, this.word('settings.side.left')],
          ],
          deck.setup.look.axis.left,
          (left) => deck.restyle('axis.left', left),
        )}
      </div>`,
      html`<h3>${this.word('settings.fit')}</h3>`,
      html`<div class="columns">
        ${(['inverted', 'locked_ratio', 'price_only'] as const).map((fit) =>
          this.#switch(deck, `axis.${fit}`, `look.axis.${fit}`),
        )}
      </div>`,
    ]
  }
}

/** Opens the chart settings at a page. */
export const openChartSettings = (from: DeckPart, shown: SettingsPage = 'look'): Promise<unknown> =>
  openDialog(from, Object.assign(new SettingsDialog(), { shown }))
