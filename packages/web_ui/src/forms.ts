import { html, nothing, svg, type TemplateResult } from 'lit'
import { live } from 'lit/directives/live.js'

import { colorSwatches } from './data.js'
import { DeckDialog, openDialog, type DialogPage } from './dialog.js'
import { icon } from './glyph.js'
import { isHex, withAlpha } from './look.js'
import { textButton, type DeckPart } from './part.js'

/** A box to tick with its name. */
export const check = (label: string, on: boolean, change: (on: boolean) => void): TemplateResult =>
  html`<label class="check">
    <input
      type="checkbox"
      .checked=${live(on)}
      @change=${(event: Event) => change((event.currentTarget as HTMLInputElement).checked)}
    />
    ${label}
  </label>`

/** A choice of one with its name. */
export const select = <T extends string | number | boolean>(
  label: string,
  options: readonly (readonly [value: T, text: string])[],
  now: T,
  change: (value: T) => void,
): TemplateResult => {
  const pick = (event: Event): void => {
    const chosen = options[(event.currentTarget as HTMLSelectElement).selectedIndex]
    if (chosen) change(chosen[0])
  }
  return html`<label class="field">
    ${label}
    <span class="pick">
      <select @change=${pick}>
        ${options.map(
          ([value, text]) => html`<option .selected=${live(value === now)}>${text}</option>`,
        )}
      </select>
      ${icon('aside', 14)}
    </span>
  </label>`
}

/** A line of text with its name, a hint and what is wrong with it. */
export const field = (
  label: string,
  value: string,
  change: (text: string) => void,
  {
    error,
    hint,
    number,
    search,
    focus,
    enter,
  }: {
    error?: string | null | undefined
    hint?: string | undefined
    number?: boolean
    search?: boolean
    focus?: boolean
    enter?: () => void
  } = {},
): TemplateResult => {
  const under = error ?? hint
  return html`<label class="field">
    ${label}
    <input
      type=${search ? 'search' : 'text'}
      inputmode=${number ? 'decimal' : nothing}
      autocomplete="off"
      ?autofocus=${focus}
      aria-label=${label}
      aria-invalid=${error ? 'true' : nothing}
      aria-description=${under ?? nothing}
      .value=${live(value)}
      @input=${(event: Event) => change((event.currentTarget as HTMLInputElement).value)}
      @keydown=${(event: KeyboardEvent) => {
        if (event.key === 'Enter' && !event.isComposing) enter?.()
      }}
    />
    ${under ? html`<span class=${error ? 'bad' : ''} role=${error ? 'alert' : nothing}>${under}</span>` : nothing}
  </label>`
}

const sample = (color: string, on = false): TemplateResult =>
  html`<svg width="28" height="24" aria-hidden="true">
    ${svg`<rect x="1.5" y="1.5" width="25" height="21" rx="3" fill=${color} stroke=${on ? 'var(--nc-focus)' : 'var(--nc-edge)'} stroke-width=${on ? 3 : 1}></rect>`}
  </svg>`

/** Asks for a color; a null one inside the answer takes the reader's own away. */
export class ColorDialog extends DeckDialog<{ color: string | null }> {
  heading = ''
  /** Whether the reader picked the color before, so it can be taken away. */
  own = false
  #text = ''
  #alpha = 1
  #wrong = false

  set color(hex: string) {
    this.#text = hex.slice(0, 7)
    this.#alpha = hex.length === 9 ? parseInt(hex.slice(7), 16) / 255 : 1
  }

  #typed(): string | null {
    const text = this.#text.trim()
    const hex = text.startsWith('#') ? text : `#${text}`
    return hex.length === 7 && isHex(hex) ? hex.toLowerCase() : null
  }

  #type(text: string): void {
    this.#text = text
    this.#wrong = false
    this.requestUpdate()
  }

  #use(): void {
    const typed = this.#typed()
    if (typed) return this.close({ color: withAlpha(typed, this.#alpha) })
    this.#wrong = true
    this.requestUpdate()
  }

  protected override page(): DialogPage {
    const now = this.#typed()
    const opacity = Math.round(this.#alpha * 100)
    const slide = (event: Event): void => {
      this.#alpha = Number((event.currentTarget as HTMLInputElement).value) / 100
      this.requestUpdate()
    }
    return {
      title: this.heading,
      width: 360,
      body: html`<div class="stack">
        <div class="swatches">
          ${colorSwatches.map((hex) => {
            const label = this.word('color.swatch', { color: hex })
            return html`<button
              type="button"
              title=${label}
              aria-label=${label}
              aria-pressed=${hex === now}
              @click=${() => this.#type(hex)}
            >
              ${sample(hex, hex === now)}
            </button>`
          })}
        </div>
        ${field(this.word('color.hex'), this.#text, (text) => this.#type(text), {
          error: this.#wrong ? this.word('color.hex.error') : null,
          enter: () => this.#use(),
        })}
        <label class="field">
          <span class="row"
            ><span class="grow">${this.word('color.opacity')}</span
            ><span class="number">${opacity}%</span></span
          >
          <input
            type="range"
            min="0"
            max="100"
            step="5"
            aria-label=${this.word('color.opacity')}
            aria-valuetext="${opacity}%"
            .value=${live(String(opacity))}
            @input=${slide}
          />
        </label>
      </div>`,
      actions: [
        this.own
          ? textButton(this.word('color.default'), () => this.close({ color: null }), {
              kind: 'quiet',
            })
          : nothing,
        textButton(this.word('color.use'), () => this.#use(), { kind: 'main' }),
      ],
    }
  }
}

/** Opens the color picker. */
export const pickColor = (
  from: DeckPart,
  start: Pick<ColorDialog, 'heading' | 'own'> & { color: string },
): Promise<{ color: string | null } | undefined> =>
  openDialog(from, Object.assign(new ColorDialog(), start))

/** A color with its name, which opens the picker; `own` tells the reader picked it. */
export const colorField = (
  from: DeckPart,
  label: string,
  color: string,
  own: boolean,
  change: (color: string | null) => void,
): TemplateResult => {
  const pick = async (): Promise<void> => {
    const picked = await pickColor(from, { heading: label, color, own })
    if (picked) change(picked.color)
  }
  const name = from.deck?.words.get('color.field', { name: label, color })
  return html`<button type="button" class="color" aria-label=${name ?? label} @click=${pick}>
    <span class="grow">${label}</span>
    ${own ? html`<span class="tiny muted">${color}</span>` : nothing}${sample(color)}
  </button>`
}

// Candles as open, close, high and low from the top in percent
const CANDLES = [
  [62, 55, 50, 68],
  [55, 60, 52, 66],
  [60, 48, 42, 63],
  [48, 44, 38, 52],
  [44, 52, 41, 57],
  [52, 58, 49, 64],
  [58, 50, 45, 61],
  [50, 38, 33, 53],
  [38, 34, 27, 42],
  [34, 41, 30, 46],
  [41, 36, 31, 45],
  [36, 26, 20, 39],
] as const

const STEP = 18

const bar = (x: number, width: number, top: number, height: number): TemplateResult =>
  svg`<rect x=${x} width=${width} y="${top}%" height="${height}%" rx="2"></rect>`

/** Candles, or rows of a list, in the tone of what is still loading. */
export const skeleton = (label: string, rows = false): TemplateResult =>
  html`<svg class="skeleton" width="100%" height="100%" role="img" aria-label=${label}>
    ${
      rows
        ? svg`<pattern id="rows" width="100%" height="40" patternUnits="userSpaceOnUse">
          <rect width="100%" height="32" rx="2"></rect>
        </pattern>
        <rect width="100%" height="100%" fill="url(#rows)"></rect>`
        : svg`<pattern id="candles" width=${STEP * CANDLES.length} height="100%" patternUnits="userSpaceOnUse">
          ${CANDLES.map(([open, close, high, low], i) => {
            const x = STEP * i
            const volume = (low - high) / 2
            return [
              bar(x + STEP / 2 - 1, 2, high, low - high),
              bar(x + 4, STEP - 8, Math.min(open, close), Math.abs(open - close)),
              bar(x + 4, STEP - 8, 100 - volume, volume),
            ]
          })}
        </pattern>
        <rect width="100%" height="100%" fill="url(#candles)"></rect>`
    }
  </svg>`
