import { html, nothing, type TemplateResult } from 'lit'
import { live } from 'lit/directives/live.js'
import type { Diagnostic, IndicatorInput, IndicatorSummary } from 'nalgo-charts'
import { builtIns } from 'nalgo-charts/indicators'

import type { ChartDeck } from './deck.js'
import { confirm, DeckDialog, openDialog, type DialogPage } from './dialog.js'
import { check, colorField, field, select, skeleton } from './forms.js'
import { isHex } from './look.js'
import { iconButton, textButton, type DeckPart } from './part.js'
import { MAX_INDICATORS, type OwnIndicator, type ShownIndicator } from './setup.js'

const START = `indicator "My indicator"
overlay

input length = 20 min 1 max 500

plot sma(chart.close, length) "Average"
`

// Quiet time after the last letter before a text is checked
const TYPING = 400

const isNumber = ({ ty }: IndicatorInput): boolean => ty === 'number' || ty === 'percent'

const numberOf = (value: unknown): number | null => {
  const number = typeof value === 'string' && value.trim() !== '' ? Number(value) : value
  return typeof number === 'number' && Number.isFinite(number) ? number : null
}

/** The settings of one indicator while they are changed. */
interface Editing {
  readonly shown: ShownIndicator
  summary: IndicatorSummary | null
  failed: boolean
  values: Record<string, unknown>
  colors: (string | null)[]
  wrong: ReadonlySet<string>
}

/** The text of an indicator while it is written. */
interface Writing {
  readonly own: OwnIndicator | null
  name: string
  text: string
  /** Null until a check is done, or after one that could not run. */
  found: readonly Diagnostic[] | null
  checking: boolean
  unnamed: boolean
}

/** The indicators of a chart: those on it, the reader's own and the built-in ones. */
export class IndicatorsDialog extends DeckDialog {
  #query = ''
  #editing: Editing | null = null
  #writing: Writing | null = null
  #turn = 0
  #wait: ReturnType<typeof setTimeout> | undefined

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#leave()
  }

  #leave(): void {
    clearTimeout(this.#wait)
    this.#turn++
    this.#editing = null
    this.#writing = null
    this.requestUpdate()
  }

  protected override page(deck: ChartDeck): DialogPage {
    if (this.#writing) return this.#script(deck, this.#writing)
    if (this.#editing) return this.#settings(deck, this.#editing)
    return { title: this.word('indicators'), shape: 'tall', body: this.#list(deck) }
  }

  #list(deck: ChartDeck): TemplateResult {
    const { indicators, own } = deck.setup
    const full = indicators.length >= MAX_INDICATORS
    const asked = this.#query.trim().toLowerCase()
    const found = builtIns.filter(({ id, name }) =>
      `${id} ${name} ${deck.indicatorName(id)}`.toLowerCase().includes(asked),
    )
    const find = (text: string): void => {
      this.#query = text
      this.requestUpdate()
    }
    const add = (id: string, name: string): TemplateResult =>
      indicators.some((one) => one.id === id)
        ? iconButton(
            'check',
            this.word('indicators.remove', { name }),
            () => deck.removeIndicator(id),
            true,
          )
        : iconButton(
            'add',
            this.word('indicators.add', { name }),
            full ? null : () => deck.addIndicator(id),
          )
    return html`
      ${
        deck.indicatorsFailed
          ? html`<div class="row" role="alert">
              <span class="grow small bad">${this.word('indicators.unavailable')}</span>
              ${textButton(this.word('chart.retry'), () => deck.applyIndicators())}
            </div>`
          : nothing
      }
      <h3>${this.word('indicators.on')}</h3>
      ${
        indicators.length === 0
          ? html`<p class="small muted">${this.word('indicators.none')}</p>`
          : nothing
      }
      ${indicators.map((one) => this.#shown(deck, one))}
      ${
        full
          ? html`<p class="small muted">
              ${this.word('indicators.limit', { count: MAX_INDICATORS })}
            </p>`
          : nothing
      }
      <h3>${this.word('indicators.own')}</h3>
      ${
        own.length === 0
          ? html`<p class="small muted">${this.word('indicators.own.none')}</p>`
          : nothing
      }
      ${own.map((one) => {
        const { id, name } = one
        return html`<div class="row">
          <span class="grow">${name}</span>
          ${iconButton('code', this.word('indicators.code', { name }), () => this.#write(one))}
          ${iconButton(
            'remove',
            this.word('indicators.delete', { name }),
            () => void this.#delete(deck, one),
          )}
          ${add(id, name)}
        </div>`
      })}
      ${textButton(this.word('indicators.new'), () => this.#write(null), { picture: 'code' })}
      <h3>${this.word('indicators.all')}</h3>
      ${field(this.word('indicators.find'), this.#query, find, { search: true })}
      ${
        found.length === 0
          ? html`<p class="small muted" role="status">${this.word('indicators.unmatched')}</p>`
          : nothing
      }
      ${found.map(({ id, description }) => {
        const name = deck.indicatorName(id)
        const about = deck.words.own[`indicator.${id}.about`] ?? description
        return html`<div class="row entry">
          <div class="grow">
            ${name}
            <div class="tiny muted">${about}</div>
          </div>
          ${add(id, name)}
        </div>`
      })}
    `
  }

  #shown(deck: ChartDeck, one: ShownIndicator): TemplateResult {
    const name = deck.indicatorName(one.id)
    const problem = deck.problems.get(one.id)
    return html`<div class="row entry">
      <div class="grow ${one.visible ? '' : 'muted'}">
        ${name}${problem ? html`<div class="tiny bad">${problem}</div>` : nothing}
      </div>
      ${iconButton(
        'settings',
        this.word('indicators.edit', { name }),
        () => void this.#edit(deck, one),
      )}
      ${iconButton(
        one.visible ? 'shown' : 'hidden',
        this.word(one.visible ? 'indicators.hide' : 'indicators.show', { name }),
        () => deck.setIndicator({ ...one, visible: !one.visible }),
      )}
      ${iconButton('close', this.word('indicators.remove', { name }), () =>
        deck.removeIndicator(one.id),
      )}
    </div>`
  }

  async #delete(deck: ChartDeck, { id, name }: OwnIndicator): Promise<void> {
    const heading = this.word('indicators.delete', { name })
    const effect = this.word('indicators.delete.effect', { name })
    if (await confirm(this, { heading, effect, yes: heading, kind: 'down' })) deck.removeOwn(id)
  }

  async #edit(deck: ChartDeck, shown: ShownIndicator): Promise<void> {
    const editing: Editing = {
      shown,
      summary: null,
      failed: false,
      values: { ...shown.inputs },
      colors: [...shown.colors],
      wrong: new Set(),
    }
    this.#editing = editing
    this.requestUpdate()
    try {
      const checked = await deck.check(deck.indicatorSource(shown.id) ?? '')
      editing.summary = checked?.summary ?? null
    } catch (error) {
      deck.report(error)
    }
    editing.failed = editing.summary === null
    this.requestUpdate()
  }

  #saveInputs(deck: ChartDeck, editing: Editing): void {
    const inputs: Record<string, unknown> = {}
    const wrong = new Set<string>()
    for (const input of editing.summary?.inputs ?? []) {
      const { name, default: start } = input
      const now = editing.values[name] ?? start
      const value = isNumber(input) ? numberOf(now) : now
      const [min, max] = [numberOf(input.min), numberOf(input.max)]
      if (
        value === null ||
        (typeof value === 'number' &&
          ((min !== null && value < min) || (max !== null && value > max)))
      ) {
        wrong.add(name)
      } else if (value !== (isNumber(input) ? numberOf(start) : start)) {
        inputs[name] = value
      }
    }
    editing.wrong = wrong
    if (wrong.size > 0) return this.requestUpdate()
    deck.setIndicator({ ...editing.shown, inputs, colors: editing.colors })
    this.#leave()
  }

  #input(deck: ChartDeck, editing: Editing, input: IndicatorInput): TemplateResult {
    const { name, ty, default: start, choices = [] } = input
    const now = editing.values[name] ?? start
    const set = (value: unknown): void => {
      editing.values = { ...editing.values, [name]: value }
      this.requestUpdate()
    }
    if (ty === 'bool') return check(name, now === true, set)
    if (ty === 'color') {
      const color = isHex(now) ? now : deck.colors.accent
      return colorField(this, name, color, now !== start, (next) => set(next ?? start))
    }
    if (choices.length > 0) {
      return select(
        name,
        choices.map((choice) => [choice, choice] as const),
        String(now),
        set,
      )
    }
    const [min, max] = [numberOf(input.min), numberOf(input.max)]
    const error =
      min !== null && max !== null
        ? this.word('input.range', { min, max })
        : this.word('input.number')
    return field(name, String(now), set, {
      number: isNumber(input),
      error: editing.wrong.has(name) ? error : null,
      enter: () => this.#saveInputs(deck, editing),
    })
  }

  #settings(deck: ChartDeck, editing: Editing): DialogPage {
    const { summary } = editing
    const recolor = (at: number, color: string | null): void => {
      const count = summary?.plots.length ?? 0
      editing.colors = Array.from({ length: count }, (_, i) =>
        i === at ? color : (editing.colors[i] ?? null),
      )
      this.requestUpdate()
    }
    const fields = [
      ...(summary?.inputs ?? []).map((input) => this.#input(deck, editing, input)),
      ...(summary?.plots ?? []).map(({ title, color }, i) => {
        // A plot whose color follows its values has none to set
        if (!color) return nothing
        const own = editing.colors[i] ?? null
        return colorField(this, title, own ?? color, own !== null, (next) => recolor(i, next))
      }),
    ].filter((one) => one !== nothing)
    const reset = (): void => {
      editing.values = {}
      editing.colors = []
      editing.wrong = new Set()
      this.requestUpdate()
    }
    return {
      title: deck.indicatorName(editing.shown.id),
      back: () => this.#leave(),
      body: editing.failed
        ? html`<p class="bad" role="alert">${this.word('indicators.unavailable')}</p>`
        : !summary
          ? html`<div class="waiting">${skeleton(this.word('chart.loading'), true)}</div>`
          : fields.length === 0
            ? html`<p class="muted">${this.word('indicators.noinputs')}</p>`
            : html`<div class="columns">${fields}</div>`,
      actions: [
        textButton(this.word('indicators.reset'), summary ? reset : null, { kind: 'quiet' }),
        textButton(this.word('save'), summary ? () => this.#saveInputs(deck, editing) : null, {
          kind: 'main',
        }),
      ],
    }
  }

  #write(own: OwnIndicator | null): void {
    this.#writing = {
      own,
      name: own?.name ?? '',
      text: own?.source ?? START,
      found: null,
      checking: true,
      unnamed: false,
    }
    void this.#check(this.#writing)
  }

  async #check(writing: Writing): Promise<void> {
    clearTimeout(this.#wait)
    const turn = ++this.#turn
    writing.checking = true
    this.requestUpdate()
    let found: readonly Diagnostic[] | null = null
    try {
      found = (await this.deck?.check(writing.text))?.diagnostics ?? null
    } catch (error) {
      this.deck?.report(error)
    }
    if (turn !== this.#turn) return
    writing.checking = false
    writing.found = found
    this.requestUpdate()
  }

  async #saveText(deck: ChartDeck, writing: Writing): Promise<void> {
    const name = writing.name.trim()
    writing.unnamed = name === ''
    await this.#check(writing)
    // The reader may have gone back meanwhile
    if (this.#writing !== writing || writing.unnamed || writing.checking) return
    if (!writing.found || writing.found.some(({ severity }) => severity === 'error')) return
    deck.saveOwn(name, writing.text, writing.own?.id)
    this.#leave()
  }

  #script(deck: ChartDeck, writing: Writing): DialogPage {
    const { found, text } = writing
    const lines = text.split('\n').length
    const bad = new Set(
      found?.filter(({ severity }) => severity === 'error').map(({ span }) => span?.line),
    )
    const type = (event: Event): void => {
      writing.text = (event.currentTarget as HTMLTextAreaElement).value
      clearTimeout(this.#wait)
      this.#wait = setTimeout(() => void this.#check(writing), TYPING)
      this.requestUpdate()
    }
    const rename = (name: string): void => {
      writing.name = name
    }
    const unavailable = !found && !writing.checking
    return {
      title: this.word('script.title'),
      width: 680,
      back: () => this.#leave(),
      body: html`<div class="stack">
        ${field(this.word('script.name'), writing.name, rename, {
          error: writing.unnamed ? this.word('script.name.error') : null,
        })}
        <label class="field">
          ${this.word('script.text')}
          <div class="code">
            <div class="lines" aria-hidden="true">
              ${Array.from(
                { length: lines },
                (_, i) => html`<div class=${bad.has(i + 1) ? 'bad' : ''}>${i + 1}</div>`,
              )}
            </div>
            <textarea
              aria-label=${this.word('script.text')}
              aria-invalid=${bad.size > 0 ? 'true' : nothing}
              rows=${Math.max(lines, 10) + 1}
              wrap="off"
              spellcheck="false"
              autocapitalize="off"
              autocomplete="off"
              .value=${live(text)}
              @input=${type}
            ></textarea>
          </div>
        </label>
        <div class="small muted" role="status">
          ${!found && writing.checking ? this.word('script.checking') : nothing}
          ${found?.length === 0 ? this.word('script.ok') : nothing}
          ${unavailable ? html`<p class="bad">${this.word('indicators.unavailable')}</p>` : nothing}
          ${found?.map(({ severity, span, message }) => {
            const wrong = severity === 'error'
            const values = { line: span?.line ?? 1, message }
            return html`<p class=${wrong ? 'bad' : ''}>
              ${this.word(wrong ? 'script.error' : 'script.warning', values)}
            </p>`
          })}
        </div>
      </div>`,
      actions: [
        textButton(this.word('script.check'), () => void this.#check(writing)),
        textButton(this.word('script.save'), () => void this.#saveText(deck, writing), {
          kind: 'main',
        }),
      ],
    }
  }
}

/** Opens the indicators. */
export const openIndicators = (from: DeckPart): Promise<unknown> =>
  openDialog(from, new IndicatorsDialog())
