import { html, nothing, type TemplateResult } from 'lit'

import type { ChartDeck } from './deck.js'
import { DeckDialog, openDialog, type DialogPage } from './dialog.js'
import { check, select } from './forms.js'
import { DeckPart, iconButton, textButton } from './part.js'
import { PATTERN_SIZES, type PatternSize } from './setup.js'
import type { WordKey } from './words.js'

/** What is known of the chart pattern the reader picked. */
export class PatternCard extends DeckPart {
  protected override view(deck: ChartDeck): unknown {
    const { pattern } = deck
    if (!pattern) return nothing
    const { kind, label, direction, expected, stage, quality, scale } = pattern
    // A pattern the app names itself; the engine's own word otherwise
    const name = deck.words.own[`pattern.kind.${kind}`] ?? label ?? ''
    const price = (word: WordKey, at: string | null | undefined): [string, string][] =>
      at ? [[this.word(word), at]] : []
    const facts: [string, string][] = [
      [this.word('pattern.stage'), this.word(`pattern.stage.${stage}` as WordKey)],
      direction
        ? [this.word('pattern.broke'), this.word(`pattern.way.${direction}`)]
        : [this.word('pattern.points'), this.word(`pattern.way.${expected ?? 'either'}`)],
      [this.word('pattern.quality'), this.word('pattern.quality.value', { quality: quality ?? 0 })],
      [this.word('pattern.size'), this.word(`pattern.size.${scale ?? 'medium'}`)],
      ...price('pattern.breakout', pattern.breakout),
      ...price('pattern.target', pattern.target),
      ...price('pattern.invalidation', pattern.invalidation),
    ]
    return html`<section class="float card" aria-label=${this.word('pattern', { name })}>
      <div class="row">
        <span class="grow strong">${name}</span>
        ${iconButton('close', this.word('pattern.close'), () => deck.clearPattern())}
      </div>
      <dl class="small">
        ${facts.map(
          ([fact, value]) =>
            html`<div class="row">
              <dt class="grow muted">${fact}</dt>
              <dd class="number">${value}</dd>
            </div>`,
        )}
      </dl>
      ${
        deck.has('drawings')
          ? textButton(this.word('pattern.copy'), () => deck.copyPattern(), { picture: 'copy' })
          : nothing
      }
    </section>`
  }
}

/** Which chart patterns to show. */
export class PatternDialog extends DeckDialog {
  #sizes: readonly PatternSize[] | null = null
  #least: number | null = null

  protected override page(deck: ChartDeck): DialogPage {
    const sizes = this.#sizes ?? deck.setup.pattern_sizes
    const quality = this.#least ?? deck.setup.pattern_quality
    const show = (): void => {
      deck.change({
        pattern_sizes: sizes,
        pattern_quality: quality,
        parts: { ...deck.setup.parts, patterns: true },
      })
      this.close()
    }
    const pick = (size: PatternSize, on: boolean): void => {
      this.#sizes = PATTERN_SIZES.filter((one) => (one === size ? on : sizes.includes(one)))
      this.requestUpdate()
    }
    const body: TemplateResult = html`<p>${this.word('pattern.settings.about')}</p>
      <h3>${this.word('pattern.size')}</h3>
      ${PATTERN_SIZES.map((size) =>
        check(this.word(`pattern.size.${size}`), sizes.includes(size), (on) => pick(size, on)),
      )}
      <p class="small bad" role="status">
        ${sizes.length === 0 ? this.word('pattern.settings.none') : nothing}
      </p>
      ${select(
        this.word('pattern.settings.least'),
        Array.from({ length: 10 }, (_, i) => [
          i + 1,
          this.word('pattern.quality.value', { quality: i + 1 }),
        ]),
        quality,
        (least) => {
          this.#least = least
          this.requestUpdate()
        },
      )}`
    return {
      title: this.word('pattern.settings'),
      width: 400,
      body,
      actions: [
        textButton(this.word('cancel'), () => this.close(), { kind: 'quiet' }),
        textButton(this.word('pattern.settings.show'), sizes.length > 0 ? show : null, {
          kind: 'main',
        }),
      ],
    }
  }
}

/** Opens the pattern settings. */
export const openPatternSettings = (from: DeckPart): Promise<unknown> =>
  openDialog(from, new PatternDialog())
