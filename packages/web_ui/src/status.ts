import { html, nothing, svg, type TemplateResult } from 'lit'

import type { ChartDeck } from './deck.js'
import { factsOf } from './drawing.js'
import { icon } from './glyph.js'
import { openIndicators } from './indicators.js'
import { DeckPart, iconButton } from './part.js'

/** The compared symbols and the indicators that did not draw. */
export class ChartNotes extends DeckPart {
  protected override view(deck: ChartDeck): unknown {
    const compared = deck.has('compare') ? deck.setup.compared : []
    if (compared.length + deck.problems.size === 0) return nothing
    return html`<div class="wrap">
      ${compared.map(({ id, label }) => {
        const failed = deck.comparedFailed.has(id)
        return html`<div class="float row note tiny">
          <svg width="8" height="8" aria-hidden="true">
            ${svg`<rect width="8" height="8" fill=${deck.comparedColor(id)}></rect>`}
          </svg>
          <span class=${failed ? 'bad' : ''}
            >${failed ? this.word('compare.failed', { symbol: label }) : label}</span
          >
          ${iconButton('close', this.word('compare.remove', { symbol: label }), () =>
            deck.uncompare(id),
          )}
        </div>`
      })}
      ${[...deck.problems].map(([id, reason]) => {
        const name = deck.indicatorName(id)
        const label = this.word('indicators.failed', { name, reason })
        return html`<button
          type="button"
          class="float tiny"
          title=${label}
          aria-label=${label}
          @click=${() => openIndicators(this)}
        >
          <span class="bad">${icon('problem')}</span>${name}
        </button>`
      })}
    </div>`
  }
}

/**
 * What goes on at the foot of a chart: a notice, the buttons of a replay, and what the next press
 * does while a tool is in hand or an order is being priced.
 */
export class ChartStatus extends DeckPart {
  protected override view(deck: ChartDeck): TemplateResult {
    return html`<div class="status" role="status">
      ${deck.notice ? html`<div class="float notice small">${deck.notice}</div>` : nothing}
      ${
        deck.picking
          ? this.#hint(this.word('replay.pick'), this.word('replay.cancel'), () =>
              deck.stopReplay(),
            )
          : deck.replaying
            ? this.#replay(deck)
            : nothing
      }
      ${this.#press(deck)}
    </div>`
  }

  #hint(text: string, away: string, leave: () => void): TemplateResult {
    return html`<div class="float row note small">
      <span>${text}</span>${iconButton('close', away, leave)}
    </div>`
  }

  #replay(deck: ChartDeck): TemplateResult {
    return html`<div class="float tools" role="toolbar" aria-label=${this.word('replay')}>
      ${iconButton('previous', this.word('replay.back'), () => deck.backReplay())}
      ${iconButton(
        deck.playing ? 'pause' : 'play',
        this.word(deck.playing ? 'replay.pause' : 'replay.play'),
        () => deck.playReplay(),
      )}
      ${iconButton('next', this.word('replay.next'), () => deck.stepReplay())}
      ${iconButton('stop', this.word('replay.exit'), () => deck.stopReplay())}
    </div>`
  }

  #press(deck: ChartDeck): unknown {
    if (deck.armed) {
      return this.#hint(this.word('trade.pick'), this.word('cancel'), () => deck.arm(null))
    }
    const { tool } = deck
    if (!tool) return nothing
    const { presses } = factsOf(tool)
    const kind =
      tool === 'path' || tool === 'brush'
        ? tool
        : presses === 1
          ? '1'
          : presses === 2
            ? '2'
            : 'many'
    const text = this.word(`draw.hint.${kind}`, {
      tool: this.word(`tool.${tool}`),
      count: presses,
    })
    return this.#hint(text, this.word('draw.away'), () => deck.pickTool(null))
  }
}
