import { html, nothing, svg, type TemplateResult } from 'lit'

import type { DrawingTool } from 'nalgo-charts'

import { toolFacts, toolGroups } from './data.js'
import type { ChartDeck } from './deck.js'
import { MAX_DRAWING_TEXT } from './deck_draw.js'
import { confirm, DeckDialog, openDialog, type DialogPage } from './dialog.js'
import { field, pickColor } from './forms.js'
import { glyph, icon, type Glyph } from './glyph.js'
import { paletteOf } from './look.js'
import { menuButton, type Entry } from './menu.js'
import { DeckPart, iconButton, textButton } from './part.js'
import { MAGNETS } from './setup.js'

/** What a drawing tool takes: its presses, and which of its settings mean something. */
export interface ToolFacts {
  readonly presses: number
  /** It is words of the reader. */
  readonly text?: boolean
  /** It can carry a label. */
  readonly label?: boolean
  readonly fill?: boolean
  readonly labels?: boolean
  readonly glyph: Glyph
}

/** The facts of a tool. */
export const factsOf = (tool: DrawingTool): ToolFacts => toolFacts[tool]

/** Asks for the words on a drawing. */
export class TextDialog extends DeckDialog<string> {
  /** The words now; null for a new drawing. */
  now: string | null = null
  /** A label may be empty, a note may not. */
  label = false
  #text: string | null = null
  #error: string | null = null

  #done(): void {
    const text = (this.#text ?? this.now ?? '').trim()
    this.#error =
      text === '' && !this.label
        ? this.word('note.empty')
        : text.length > MAX_DRAWING_TEXT
          ? this.word('note.long', { count: MAX_DRAWING_TEXT })
          : null
    if (this.#error === null) this.close(text)
    else this.requestUpdate()
  }

  protected override page(): DialogPage {
    const fresh = this.now === null
    const hint = this.label
      ? fresh
        ? undefined
        : this.word('label.hint')
      : fresh
        ? this.word('note.hint')
        : undefined
    const type = (text: string): void => {
      this.#text = text
    }
    return {
      title: this.word(this.label ? 'label.title' : 'note.title'),
      width: 380,
      body: field(
        this.word(this.label ? 'label.field' : 'note.field'),
        this.#text ?? this.now ?? '',
        type,
        { error: this.#error, hint, focus: true, enter: () => this.#done() },
      ),
      actions: [
        textButton(this.word('cancel'), () => this.close(), { kind: 'quiet' }),
        textButton(this.word(fresh && !this.label ? 'note.place' : 'save'), () => this.#done(), {
          kind: 'main',
        }),
      ],
    }
  }
}

/** Takes a drawing tool in hand; one that is words of the reader asks for them first. */
export const useTool = async (from: DeckPart, tool: DrawingTool): Promise<void> => {
  if (!factsOf(tool).text) return from.deck?.pickTool(tool)
  const text = await openDialog(from, new TextDialog())
  if (text !== undefined) from.deck?.pickTool(tool, text)
}

/** Asks before every drawing goes. */
export const clearDrawings = async (from: DeckPart): Promise<void> => {
  const { deck } = from
  if (!deck) return
  const { words } = deck
  const sure = await confirm(from, {
    heading: words.get('draw.clear'),
    effect: words.get('draw.clear.effect', { symbol: deck.symbol.label }),
    yes: words.get('draw.clear.confirm'),
    kind: 'down',
  })
  if (sure) deck.clearDrawings()
}

/** The next magnet of a button that goes round them. */
export const turnMagnet = (deck: ChartDeck): { label: string; press: () => void } => {
  const at = MAGNETS.findIndex((one) => one === deck.setup.magnet)
  const magnet = MAGNETS[(at + 1) % MAGNETS.length] ?? 'off'
  return {
    label: deck.words.get(`magnet.next.${magnet}`),
    press: () => deck.change({ magnet }),
  }
}

/** Every drawing tool by group in a sheet from the foot of the screen, for a phone. */
export class ToolSheet extends DeckDialog<DrawingTool> {
  protected override page(deck: ChartDeck): DialogPage {
    return {
      title: this.word('draw.pick'),
      shape: 'sheet',
      body: toolGroups.map(
        ({ id, tools }) =>
          html`<h3>${this.word(`group.${id}`)}</h3>
            <div class="wrap">
              ${tools.map(
                (tool) =>
                  html`<button
                    type="button"
                    class="chip"
                    aria-pressed=${tool === deck.tool}
                    @click=${() => this.close(tool)}
                  >
                    ${glyph(factsOf(tool).glyph, 18)} ${this.word(`tool.${tool}`)}
                  </button>`,
              )}
            </div>`,
      ),
    }
  }
}

/** The drawing tools down the side of a chart: a button per group with the tool last used from it. */
export class DrawingRail extends DeckPart {
  readonly #last = new Map<string, DrawingTool>()

  protected override view(deck: ChartDeck): TemplateResult {
    const magnet = turnMagnet(deck)
    const any = deck.drawings.length > 0
    const one = deck.selected !== null
    return html`<div
      class="rail"
      role="toolbar"
      aria-label=${this.word('draw.tools')}
      aria-orientation="vertical"
    >
      ${iconButton('pointer', this.word('draw.pointer'), () => deck.pickTool(null), deck.tool === null)}
      ${toolGroups.map(({ id, tools }) => this.#group(deck, id, tools))}
      <hr />
      ${iconButton('magnet', magnet.label, magnet.press, deck.setup.magnet !== 'off')}
      ${iconButton(
        deck.hidden ? 'hidden' : 'shown',
        this.word(deck.hidden ? 'draw.show' : 'draw.hide'),
        any ? () => deck.toggleHidden() : null,
        deck.hidden,
      )}
      ${iconButton(
        deck.allLocked ? 'locked' : 'unlocked',
        this.word(deck.allLocked ? 'draw.unlock' : 'draw.lock'),
        any ? () => deck.toggleLocked() : null,
        deck.allLocked,
      )}
      ${iconButton('copy', this.word('draw.copy'), one ? () => deck.copyDrawing() : null)}
      ${iconButton('paste', this.word('draw.paste'), () => deck.pasteDrawing())}
      ${iconButton('clear', this.word('draw.clear'), any ? () => void clearDrawings(this) : null)}
    </div>`
  }

  #group(
    deck: ChartDeck,
    id: (typeof toolGroups)[number]['id'],
    tools: readonly DrawingTool[],
  ): TemplateResult {
    const held = tools.find((tool) => tool === deck.tool)
    const shown = held ?? this.#last.get(id) ?? tools[0]
    if (!shown) return html``
    const use = (tool: DrawingTool): void => {
      this.#last.set(id, tool)
      void useTool(this, tool)
      this.requestUpdate()
    }
    const entries = (): Entry[] =>
      tools.map((tool) => ({
        text: this.word(`tool.${tool}`),
        run: () => use(tool),
        checked: tool === held,
        picture: glyph(factsOf(tool).glyph, 18),
      }))
    const more = this.word('group.more', { group: this.word(`group.${id}`) })
    const picture = glyph(factsOf(shown).glyph, 18)
    // A finger would miss the narrow arrow, so there the whole button opens the menu
    if (deck.touch) return menuButton(more, entries, picture, { face: held ? 'on' : '' })
    const name = this.word(`tool.${shown}`)
    return html`<div class="tools">
      <button
        type="button"
        class="square"
        title=${name}
        aria-label=${name}
        aria-pressed=${held !== undefined}
        @click=${() => (held ? deck.pickTool(null) : use(shown))}
      >
        ${picture}
      </button>
      ${menuButton(more, entries, icon('aside', 14), { square: false, face: 'thin' })}
    </div>`
  }
}

const WIDTHS = [1, 2, 3, 4, 6]
const DASHES = ['solid', 'dashed', 'dotted'] as const
const DASH = { solid: '', dashed: '5 3', dotted: '2 3' }

const stroke = (width: number, dash: (typeof DASHES)[number] = 'solid'): TemplateResult =>
  html`<svg width="18" height="12" aria-hidden="true">
    ${svg`<line x2="18" y1="6" y2="6" stroke="currentColor" stroke-width=${width} stroke-dasharray=${DASH[dash]}></line>`}
  </svg>`

/** The settings of the selected drawing, in a bar a pointer moves by its grip. */
export class DrawingBar extends DeckPart {
  #x = 0
  #y = 0
  #from: { x: number; y: number } | null = null
  readonly #room = new ResizeObserver(() => this.#place())

  override connectedCallback(): void {
    super.connectedCallback()
    this.#room.observe(this)
    if (this.offsetParent) this.#room.observe(this.offsetParent)
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#room.disconnect()
  }

  // Top center, moved by the reader but never out of the chart
  #place(): void {
    const area = this.offsetParent
    if (!area) return
    const gap = 4
    const within = (at: number, room: number): number => Math.max(gap, Math.min(at, room - gap))
    const right = area.clientWidth - this.offsetWidth
    const x = within(right / 2 + this.#x, right)
    const y = within(2 * gap + this.#y, area.clientHeight - this.offsetHeight)
    this.style.transform = `translate(${x}px, ${y}px)`
    this.#x = x - right / 2
    this.#y = y - 2 * gap
  }

  readonly #grab = (event: PointerEvent): void => {
    ;(event.currentTarget as Element).setPointerCapture(event.pointerId)
    this.#from = { x: event.clientX - this.#x, y: event.clientY - this.#y }
  }

  readonly #move = (event: PointerEvent): void => {
    if (!this.#from) return
    this.#x = event.clientX - this.#from.x
    this.#y = event.clientY - this.#from.y
    this.#place()
  }

  readonly #drop = (): void => {
    this.#from = null
  }

  async #recolor(deck: ChartDeck, color: string, own: boolean): Promise<void> {
    const picked = await pickColor(this, { heading: this.word('style.color'), color, own })
    if (picked) deck.styleDrawing({ color: picked.color })
  }

  async #rewrite(deck: ChartDeck, now: string | null, label: boolean): Promise<void> {
    const text = await openDialog(this, Object.assign(new TextDialog(), { now, label }))
    if (text !== undefined) deck.editDrawing({ text })
  }

  protected override view(deck: ChartDeck): unknown {
    const { selected } = deck
    if (!selected) return nothing
    const { tool, style = {}, locked = false, text = '' } = selected
    const facts = factsOf(tool)
    const color = style.color ?? paletteOf(deck.setup.look.palette, deck.colors).accent
    const { width = 1, dash = 'solid', fill = true, labels = true } = style
    const own = style.color !== undefined
    const words = facts.text ? 'style.text' : text ? 'style.label.change' : 'style.label.add'
    const swatch = svg`<circle cx="8" cy="8" r="7.5" fill=${color} stroke="var(--nc-edge)"></circle>`
    const name = this.word('style.color')
    return html`<div
      class="float tools scroll"
      role="toolbar"
      aria-label=${this.word('style', { tool: this.word(`tool.${tool}`) })}
    >
      <div
        class="grip"
        title=${this.word('style.move')}
        @pointerdown=${this.#grab}
        @pointermove=${this.#move}
        @lostpointercapture=${this.#drop}
      >
        ${icon('grip')}
      </div>
      <button
        type="button"
        class="square"
        title=${name}
        aria-label=${name}
        @click=${() => this.#recolor(deck, color, own)}
      >
        <svg width="16" height="16" aria-hidden="true">${swatch}</svg>
      </button>
      ${menuButton(
        this.word('style.width', { width }),
        () =>
          WIDTHS.map((one) => ({
            text: this.word('style.width.value', { width: one }),
            run: () => deck.styleDrawing({ width: one }),
            checked: one === width,
            picture: stroke(one),
          })),
        stroke(width),
      )}
      ${menuButton(
        this.word(`style.${dash}`),
        () =>
          DASHES.map((one) => ({
            text: this.word(`style.${one}`),
            run: () => deck.styleDrawing({ dash: one }),
            checked: one === dash,
            picture: stroke(1.5, one),
          })),
        stroke(1.5, dash),
      )}
      ${
        facts.fill
          ? iconButton(
              'fill',
              this.word('style.fill'),
              () => deck.styleDrawing({ fill: !fill }),
              fill,
            )
          : nothing
      }
      ${
        facts.labels
          ? iconButton(
              'label',
              this.word('style.labels'),
              () => deck.styleDrawing({ labels: !labels }),
              labels,
            )
          : nothing
      }
      ${
        facts.text || facts.label
          ? iconButton(
              'text',
              this.word(words),
              () => void this.#rewrite(deck, text || facts.text ? text : null, !facts.text),
            )
          : nothing
      }
      ${iconButton('copy', this.word('style.duplicate'), () =>
        deck.editDrawing({ do: 'duplicate' }),
      )}
      ${iconButton(
        locked ? 'locked' : 'unlocked',
        this.word(locked ? 'style.unlock' : 'style.lock'),
        () => deck.editDrawing({ locked: !locked }),
        locked,
      )}
      ${iconButton(
        'remove',
        this.word(locked ? 'style.delete.locked' : 'style.delete'),
        // The engine keeps a locked drawing, so the button waits until it is freed
        locked ? null : () => deck.editDrawing({ do: 'delete' }),
      )}
      ${menuButton(
        this.word('more'),
        () => [
          { text: this.word('style.front'), run: () => deck.editDrawing({ do: 'front' }) },
          { text: this.word('style.back'), run: () => deck.editDrawing({ do: 'back' }) },
        ],
        icon('more'),
      )}
    </div>`
  }
}
