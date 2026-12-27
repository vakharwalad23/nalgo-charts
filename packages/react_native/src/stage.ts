// The half of a chart that lives on the UI thread: frames, painting and touches. The engine is called
// from there directly, so a busy JavaScript thread holds none of them up. A worklet takes along what it
// calls when it is defined, so each stands below those.

import {
  AlphaType,
  ColorType,
  FilterMode,
  MipmapMode,
  Skia,
  TextAlign,
  TileMode,
  VertexMode,
  type SkCanvas,
  type SkPaint,
  type SkPicture,
  type SkVertices,
} from '@shopify/react-native-skia'
import type { GestureTouchEvent } from 'react-native-gesture-handler'
import { GestureStateManager } from 'react-native-gesture-handler'
import { makeMutable, type SharedValue } from 'react-native-reanimated'
import { scheduleOnRN } from 'react-native-worklets'

import type { NativeChart } from './engine.js'

const READY = 1
const WANTED = 8
const MOVING = 2
const WANTS_HISTORY = 4
const REDRAW = 1
const NEED_HISTORY = 2

const DOWN = 0
const MOVE = 1
const UP = 2
const CANCEL = 3
const LEAVE = 4
const MOUSE = 0
const TOUCH = 1

// Words come in one round; a second one covers words that only show once the first are measured
const WORD_ROUNDS = 3
// Room around a word for strokes that reach past its box
const ROOM = 2
// How long a finger rests before it moves the crosshair instead of the chart
const LONG_PRESS_MS = 450
// The longest gap between two taps that reset the view
const DOUBLE_TAP_MS = 300
// How far a finger may drift and still count as resting or tapping
const SLOP = 8

/** What a thread draws with: the letters and marks as a paint, and an object to hand triangles over. */
export interface Ink {
  version: number
  paint: SkPaint
  triangles: SkVertices
}

/** What the UI thread keeps of a chart. */
interface State {
  chart: NativeChart | null
  ink: Ink | null
  width: number
  height: number
  scale: number
  /** Whether moves glide. */
  smooth: boolean
  font: string
  /** A frame is on its way. */
  asked: boolean
  /** The JavaScript thread was told of a picture and has not looked at it yet. */
  told: boolean
  respond: ((flags: number) => void) | null
  drawn: (() => void) | null
  // One finger on the chart: where it went down, whether it moved, and whether it drives the
  // crosshair now. A second finger makes the gesture a pinch and ends both
  fingers: number
  finger: number
  press: number
  x: number
  y: number
  moved: boolean
  crosshair: boolean
  tapAt: number
  tapX: number
  tapY: number
}

/** The two values the threads share: what is shown, and what the UI thread keeps. */
export interface Stage {
  picture: SharedValue<SkPicture>
  state: SharedValue<State>
}

const nothing = (): SkPicture => {
  const recorder = Skia.PictureRecorder()
  recorder.beginRecording(Skia.XYWHRect(0, 0, 1, 1))
  return recorder.finishRecordingAsPicture()
}

/** A stage with no chart on it yet. */
export const createStage = (): Stage => ({
  picture: makeMutable(nothing()),
  state: makeMutable<State>({
    chart: null,
    ink: null,
    width: 0,
    height: 0,
    scale: 1,
    smooth: true,
    font: '',
    asked: false,
    told: false,
    respond: null,
    drawn: null,
    fingers: 0,
    finger: -1,
    press: 0,
    x: 0,
    y: 0,
    moved: false,
    crosshair: false,
    tapAt: 0,
    tapX: 0,
    tapY: 0,
  }),
})

// Draws the words the chart's own face has no letters for with the fonts of the phone
const supplyWords = (chart: NativeChart, font: string): void => {
  'worklet'
  const families = font.split(',').map((name) => name.trim())
  const named = families.filter((name) => name !== 'system-ui' && name !== 'sans-serif')
  for (const { text, px } of JSON.parse(chart.wanted()) as { text: string; px: number }[]) {
    const paragraph = Skia.ParagraphBuilder.Make({ textAlign: TextAlign.Left, maxLines: 1 })
      .pushStyle({
        color: Skia.Color('white'),
        fontSize: px,
        ...(named.length > 0 ? { fontFamilies: named } : {}),
      })
      .addText(text)
      .pop()
      .build()
    paragraph.layout(100_000)
    const advance = paragraph.getLongestLine()
    const width = Math.ceil(advance) + 2 * ROOM
    const height = Math.ceil(paragraph.getHeight())
    const [line] = paragraph.getLineMetrics()
    const surface = Skia.Surface.Make(width, height)
    let taken = false
    if (surface && line) {
      paragraph.paint(surface.getCanvas(), ROOM, 0)
      const pixels = surface.makeImageSnapshot().readPixels()
      if (pixels instanceof Uint8Array) {
        const alpha = new Uint8Array(width * height)
        for (let i = 0; i < alpha.length; i++) alpha[i] = pixels[i * 4 + 3] ?? 0
        const top = -Math.round(line.baseline)
        taken = chart.supply(alpha, width, height, -ROOM, top, advance)
      }
    }
    // A word that is not taken would be asked for again on every frame
    if (!taken) chart.supply(new Uint8Array(0), 0, 0, 0, 0, advance)
  }
}

/** Builds the picture with every word it needs; false when there is none to show. */
export const build = (chart: NativeChart, scale: number, font: string): boolean => {
  'worklet'
  let flags = chart.render(scale)
  for (let round = 0; (flags & WANTED) !== 0 && round < WORD_ROUNDS; round++) {
    supplyWords(chart, font)
    flags = chart.render(scale)
  }
  return (flags & READY) !== 0
}

/** Draws what `build` built, and returns the ink for the next time. */
export const draw = (chart: NativeChart, canvas: SkCanvas, last: Ink | null): Ink => {
  'worklet'
  const ink = last ?? {
    version: 0,
    paint: Skia.Paint(),
    triangles: Skia.MakeVertices(VertexMode.Triangles, []),
  }
  const atlas = chart.atlas(ink.version)
  if (atlas) {
    const { version, width, height, bytes } = atlas
    const info = { width, height, colorType: ColorType.RGBA_8888, alphaType: AlphaType.Premul }
    const data = Skia.Data.fromBytes(new Uint8Array(bytes))
    const image = Skia.Image.MakeImage(info, data, width * 4)
    if (image) {
      const { Clamp } = TileMode
      ink.paint.setShader(
        image.makeShaderOptions(Clamp, Clamp, FilterMode.Nearest, MipmapMode.None),
      )
      ink.version = version
    }
  }
  chart.draw(canvas, ink.triangles, ink.paint)
  return ink
}

/** Asks for a frame; many calls before the next one draw once. */
export const ask = (stage: Stage): void => {
  'worklet'
  const step = (now: number): void => {
    const state = stage.state.value
    const { chart, width, height, scale } = state
    state.asked = false
    if (!chart || width === 0 || height === 0) return
    // The time the frame is shown for, not the clock, so every step is one frame long
    const motion = state.smooth ? chart.nalgo_chart_advance(1, now) : 0
    if (build(chart, scale, state.font)) {
      const recorder = Skia.PictureRecorder()
      const canvas = recorder.beginRecording(Skia.XYWHRect(0, 0, width, height))
      state.ink = draw(chart, canvas, state.ink)
      stage.picture.value = recorder.finishRecordingAsPicture()
      if (!state.told && state.drawn) {
        state.told = true
        scheduleOnRN(state.drawn)
      }
    }
    if (motion & WANTS_HISTORY && state.respond) scheduleOnRN(state.respond, NEED_HISTORY)
    if (motion & MOVING) next()
  }
  const next = (): void => {
    const state = stage.state.value
    if (state.asked || !state.chart) return
    state.asked = true
    requestAnimationFrame(step)
  }
  next()
}

/** What the JavaScript thread sets on a stage. */
export type StageSettings = Partial<
  Pick<
    State,
    | 'chart'
    | 'ink'
    | 'width'
    | 'height'
    | 'scale'
    | 'smooth'
    | 'font'
    | 'told'
    | 'respond'
    | 'drawn'
  >
>

/** Changes a stage and asks for a frame. */
export const setStage = (stage: Stage, settings: StageSettings, redraw: boolean): void => {
  'worklet'
  Object.assign(stage.state.value, settings)
  if (redraw) ask(stage)
}

const pointer = (
  stage: Stage,
  kind: number,
  id: number,
  device: number,
  x: number,
  y: number,
  at: number,
): void => {
  'worklet'
  const state = stage.state.value
  const flags = state.chart?.nalgo_chart_pointer(1, kind, id, device, x, y, at) ?? 0
  if (flags & REDRAW) ask(stage)
  const rest = flags & ~REDRAW
  if (rest !== 0 && state.respond) scheduleOnRN(state.respond, rest)
}

// A resting finger hands the gesture to the crosshair: the touch is cancelled and the finger moves on
// as a hovering mouse. One that rests on a line or a handle keeps hold of it
const rest = (stage: Stage, press: number): void => {
  'worklet'
  const state = stage.state.value
  const { finger, x, y } = state
  if (press !== state.press || finger < 0 || state.moved || state.fingers !== 1) return
  if (state.chart?.nalgo_chart_holding(1)) return
  pointer(stage, CANCEL, finger, TOUCH, x, y, NaN)
  state.crosshair = true
  pointer(stage, MOVE, finger, MOUSE, x, y, NaN)
}

/** Fingers that went down. */
export const touchDown = (stage: Stage, event: GestureTouchEvent): void => {
  'worklet'
  const state = stage.state.value
  const at = performance.now()
  // Else a list around the chart would scroll away under the finger
  if (state.fingers === 0) GestureStateManager.activate(event.handlerTag)
  for (const { id, x, y } of event.changedTouches) {
    state.fingers++
    state.press++
    if (state.crosshair) pointer(stage, LEAVE, state.finger, MOUSE, x, y, NaN)
    state.crosshair = false
    if (state.fingers > 1) {
      state.finger = -1
    } else {
      state.finger = id
      state.x = x
      state.y = y
      state.moved = false
      const { press } = state
      setTimeout(() => rest(stage, press), LONG_PRESS_MS)
    }
    pointer(stage, DOWN, id, TOUCH, x, y, at)
  }
}

/** Fingers that moved. */
export const touchMove = (stage: Stage, event: GestureTouchEvent): void => {
  'worklet'
  const state = stage.state.value
  const at = performance.now()
  for (const { id, x, y } of event.changedTouches) {
    if (id === state.finger) {
      if (Math.hypot(x - state.x, y - state.y) > SLOP) state.moved = true
      if (state.crosshair) {
        pointer(stage, MOVE, id, MOUSE, x, y, NaN)
        continue
      }
    }
    pointer(stage, MOVE, id, TOUCH, x, y, at)
  }
}

/** Fingers that lifted, or that the system took away. */
export const touchUp = (stage: Stage, event: GestureTouchEvent, taken: boolean): void => {
  'worklet'
  const state = stage.state.value
  const at = performance.now()
  for (const { id, x, y } of event.changedTouches) {
    state.fingers = Math.max(0, state.fingers - 1)
    state.press++
    const own = id === state.finger
    state.finger = -1
    if (own && state.crosshair) {
      state.crosshair = false
      pointer(stage, LEAVE, id, MOUSE, x, y, NaN)
      continue
    }
    pointer(stage, taken ? CANCEL : UP, id, TOUCH, x, y, at)
    if (!own || state.moved || taken) continue
    const near = Math.hypot(x - state.tapX, y - state.tapY) <= SLOP * 2
    if (state.tapAt > 0 && at - state.tapAt <= DOUBLE_TAP_MS && near) {
      state.tapAt = 0
      state.chart?.nalgo_chart_reset_view(1)
      ask(stage)
    } else {
      state.tapAt = at
      state.tapX = x
      state.tapY = y
    }
  }
  if (event.numberOfTouches === 0) {
    state.fingers = 0
    GestureStateManager.deactivate(event.handlerTag)
  }
}
