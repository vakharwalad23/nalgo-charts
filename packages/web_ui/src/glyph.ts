import { svg, type TemplateResult } from 'lit'

import { icons } from './data.js'

/** A picture on a square of 18, as `ui/icons.json` describes it. */
export interface Glyph {
  readonly lines?: readonly (readonly number[])[]
  readonly boxes?: readonly (readonly number[])[]
  readonly ovals?: readonly (readonly number[])[]
  readonly fills?: readonly (readonly number[])[]
  readonly wash?: readonly (readonly number[])[]
  readonly dots?: readonly number[]
}

const through = (points: readonly number[]): string => `M${points.join(' ')}`

const box = ([left = 0, top = 0, right = 0, bottom = 0]: readonly number[]): string =>
  `M${left} ${top}H${right}V${bottom}H${left}Z`

const oval = ([left = 0, top = 0, right = 0, bottom = 0]: readonly number[]): string => {
  const [rx, ry, y] = [(right - left) / 2, (bottom - top) / 2, (top + bottom) / 2]
  const half = `A${rx} ${ry} 0 0 1`
  return `M${left} ${y}${half} ${right} ${y}${half} ${left} ${y}`
}

const DOT = 1.6

const dots = (at: readonly number[]): string => {
  let path = ''
  for (let i = 0; i + 1 < at.length; i += 2) {
    const [x = 0, y = 0] = [at[i], at[i + 1]]
    path += oval([x - DOT, y - DOT, x + DOT, y + DOT])
  }
  return path
}

/** Draws a picture in the color of the text around it. */
export const glyph = (picture: Glyph, size = 16): TemplateResult => {
  const { lines = [], boxes = [], ovals = [], fills = [], wash = [] } = picture
  const stroke = [...lines.map(through), ...boxes.map(box), ...ovals.map(oval)].join('')
  const fill = fills.map(box).join('') + dots(picture.dots ?? [])
  return svg`<svg width=${size} height=${size} viewBox="0 0 18 18" aria-hidden="true">
    <path d=${wash.map(through).join('')} fill="currentColor" opacity="0.3"></path>
    <path d=${stroke} fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"></path>
    <path d=${fill} fill="currentColor"></path>
  </svg>`
}

/** Draws the picture of a control. */
export const icon = (name: keyof typeof icons, size = 16): TemplateResult =>
  glyph(icons[name], size)
