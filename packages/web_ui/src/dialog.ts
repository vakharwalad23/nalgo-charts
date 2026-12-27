import { html, nothing, type TemplateResult } from 'lit'

import type { ChartDeck } from './deck.js'
import { DeckPart, iconButton, textButton } from './part.js'

/** What a dialog is made of. */
export interface DialogPage {
  title: string
  body: unknown
  /** What stays in sight above the buttons while the body scrolls. */
  status?: unknown
  /** Its buttons. */
  actions?: unknown
  /** Goes one page back inside the dialog. */
  back?: (() => void) | undefined
  /** `tall` and `half` keep their height, `sheet` comes from the foot of the screen. */
  shape?: 'tall' | 'half' | 'sheet'
  /** Its widest, in pixels. */
  width?: number
  /** Whether the chart behind stays in sight. */
  light?: boolean
}

/** A dialog of a deck. It holds the focus and gives it back, which the browser's own does. */
export abstract class DeckDialog<Answer = void> extends DeckPart {
  #answer: Answer | undefined
  #done: ((answer: Answer | undefined) => void) | undefined

  /** The parts of the dialog. */
  protected abstract page(deck: ChartDeck): DialogPage

  /** Shows the dialog in an element; the answer is undefined when the reader left it. */
  ask(within: HTMLElement | ShadowRoot): Promise<Answer | undefined> {
    return new Promise((done) => {
      this.#done = done
      within.append(this)
    })
  }

  /** Closes the dialog with an answer. */
  protected close(answer?: Answer): void {
    this.#answer = answer
    this.renderRoot.querySelector('dialog')?.close()
    this.remove()
  }

  protected override firstUpdated(): void {
    this.renderRoot.querySelector('dialog')?.showModal()
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#end()
  }

  #end(): void {
    this.#done?.(this.#answer)
    this.#done = undefined
  }

  // After Escape; the event of a dialog inside this one comes here too
  readonly #closed = (event: Event): void => {
    if (event.target === event.currentTarget) this.remove()
  }

  // A press beside the dialog leaves it; one that began inside, such as selecting text, does not
  readonly #beside = (event: PointerEvent): void => {
    if (event.target === event.currentTarget) this.close()
  }

  protected override view(deck: ChartDeck): TemplateResult {
    const { title, body, status, actions, back, shape = '', width, light } = this.page(deck)
    if (width) this.style.setProperty('--width', `${width}px`)
    return html`<dialog
      class="${shape} ${light ? 'light' : ''}"
      aria-labelledby="title"
      @close=${this.#closed}
      @pointerdown=${this.#beside}
    >
      <div class="page">
        <div class="row">
          ${back ? iconButton('back', this.word('back'), back) : nothing}
          <h2 id="title" class="grow">${title}</h2>
          ${iconButton('close', this.word('close'), () => this.close())}
        </div>
        <div class="body">${body}</div>
        ${status ? html`<div class="status">${status}</div>` : nothing}
        ${actions ? html`<div class="actions">${actions}</div>` : nothing}
      </div>
    </dialog>`
  }
}

/** Opens a dialog over the part a control belongs to; undefined when the reader left it. */
export const openDialog = <Answer>(
  from: DeckPart,
  dialog: DeckDialog<Answer>,
): Promise<Answer | undefined> => {
  dialog.deck = from.deck
  // Beside the control, so it takes the colors and goes with it
  return dialog.ask(from.renderRoot as ShadowRoot)
}

/** Asks before something that cannot be taken lightly. */
export class ConfirmDialog extends DeckDialog<true> {
  heading = ''
  effect = ''
  yes = ''
  kind: 'up' | 'down' = 'down'

  protected override page(): DialogPage {
    return {
      title: this.heading,
      width: 400,
      body: html`<p>${this.effect}</p>`,
      actions: [
        textButton(this.word('cancel'), () => this.close(), { kind: 'quiet' }),
        textButton(this.yes, () => this.close(true), { kind: this.kind }),
      ],
    }
  }
}

/** Asks a question; true for yes. */
export const confirm = async (
  from: DeckPart,
  question: Pick<ConfirmDialog, 'heading' | 'effect' | 'yes' | 'kind'>,
): Promise<boolean> =>
  (await openDialog(from, Object.assign(new ConfirmDialog(), question))) === true
