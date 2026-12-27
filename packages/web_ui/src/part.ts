import {
  html,
  LitElement,
  nothing,
  type PropertyDeclarations,
  type PropertyValues,
  type TemplateResult,
} from 'lit'

import type { icons } from './data.js'
import type { ChartDeck } from './deck.js'
import { icon } from './glyph.js'
import { lightness, type UiColors } from './look.js'
import { styles } from './styles.js'
import type { WordKey } from './words.js'

const property = (name: string): string =>
  `--nc-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`

/** An element that shows something of a deck and follows its changes. */
export abstract class DeckPart extends LitElement {
  static override styles = [styles]
  static override properties: PropertyDeclarations = { deck: { attribute: false } }

  /** The chart this part belongs to. */
  declare deck: ChartDeck | null

  #heard: ChartDeck | null = null
  #stop: (() => void) | undefined
  #colors: UiColors | null = null

  constructor() {
    super()
    this.deck = null
  }

  override connectedCallback(): void {
    super.connectedCallback()
    this.#hear()
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#stop?.()
    this.#stop = undefined
    this.#heard = null
  }

  #hear(): void {
    if (this.deck === this.#heard) return
    this.#stop?.()
    this.#heard = this.deck
    this.#stop = this.deck?.subscribe(() => this.requestUpdate())
  }

  protected override willUpdate(_changed: PropertyValues): void {
    const { deck } = this
    this.#hear()
    if (!deck) return
    this.toggleAttribute('data-touch', deck.touch)
    if (deck.colors === this.#colors) return
    this.#colors = deck.colors
    for (const [name, color] of Object.entries(deck.colors)) {
      this.style.setProperty(property(name), color)
    }
    // The browser's own lists, boxes and scroll bars follow
    this.style.colorScheme = lightness(deck.colors.ground) > 0.5 ? 'light' : 'dark'
  }

  protected override render(): unknown {
    return this.deck ? this.view(this.deck) : nothing
  }

  /** What the part shows. */
  protected abstract view(deck: ChartDeck): unknown

  /** A text of the deck. */
  protected word(key: WordKey, values?: Record<string, string | number>): string {
    return this.deck?.words.get(key, values) ?? ''
  }
}

/** A square button with a picture and a name for screen readers and the tooltip. */
export const iconButton = (
  picture: keyof typeof icons,
  label: string,
  press: ((event: Event) => void) | null,
  pressed?: boolean,
): TemplateResult =>
  html`<button
    type="button"
    class="square"
    title=${label}
    aria-label=${label}
    aria-pressed=${pressed ?? nothing}
    ?disabled=${press === null}
    @click=${press ?? nothing}
  >
    ${icon(picture)}
  </button>`

/** A button with a word; `kind` is `quiet`, `main`, `up` or `down`. */
export const textButton = (
  text: string,
  press: (() => void) | null,
  {
    kind = '',
    label,
    picture,
    pressed,
  }: {
    kind?: '' | 'quiet' | 'main' | 'up' | 'down'
    label?: string
    picture?: keyof typeof icons | undefined
    pressed?: boolean
  } = {},
): TemplateResult =>
  html`<button
    type="button"
    class="solid ${kind}"
    title=${label ?? nothing}
    aria-label=${label ?? nothing}
    aria-pressed=${pressed ?? nothing}
    ?disabled=${press === null}
    @click=${press ?? nothing}
  >
    ${picture ? icon(picture) : nothing}<span class="cut">${text}</span>
  </button>`
