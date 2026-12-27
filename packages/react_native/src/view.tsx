import { Canvas, Picture } from '@shopify/react-native-skia'
import { useEffect, useMemo, useRef, useState, type ReactElement } from 'react'
import {
  PixelRatio,
  View,
  type LayoutChangeEvent,
  type StyleProp,
  type ViewStyle,
} from 'react-native'
import {
  GestureDetector,
  GestureHandlerRootView,
  useManualGesture,
  type GestureTouchEvent,
} from 'react-native-gesture-handler'

import { Chart } from './chart.js'
import { follow, type ChartHooks, type MountedChart } from './follow.js'
import type { ChartOptions } from './options.js'
import { createStage, touchDown, touchMove, touchUp } from './stage.js'

/** Every option of a chart, what to call once it is there, and the style of the view around it. */
export interface NalgoChartProps extends ChartOptions, ChartHooks<Chart> {
  /** Fills its parent when left out. */
  style?: StyleProp<ViewStyle>
  testID?: string
}

const FILL = { flex: 1 } as const

/** A chart as a React component. For trades, call `tick` on the chart `onReady` hands over. */
export const NalgoChart = ({ style, testID, ...props }: NalgoChartProps): ReactElement => {
  const [stage] = useState(createStage)
  const [label, setLabel] = useState<string>()
  const chart = useRef<Chart | null>(null)
  const size = useRef({ width: 0, height: 0 })
  const mounted = useRef<MountedChart<NalgoChartProps> | null>(null)
  const latest = useRef<NalgoChartProps>(props)

  // Runs before the one below on the first render, so the chart starts with the present properties
  useEffect(() => {
    latest.current = props
    mounted.current?.update(props)
  })
  useEffect(() => {
    const { onReady: _ready, onError: _error, events: _events, ...options } = latest.current
    const make = async (): Promise<Chart> => {
      const made = new Chart(stage, options, setLabel)
      chart.current = made
      made.resize(size.current.width, size.current.height, PixelRatio.get())
      return made
    }
    const following = follow<Chart, NalgoChartProps>(make(), latest.current)
    mounted.current = following
    return () => {
      mounted.current = null
      chart.current = null
      following.destroy()
    }
  }, [stage])

  const gesture = useManualGesture({
    onTouchesDown: (event: GestureTouchEvent) => {
      'worklet'
      touchDown(stage, event)
    },
    onTouchesMove: (event: GestureTouchEvent) => {
      'worklet'
      touchMove(stage, event)
    },
    onTouchesUp: (event: GestureTouchEvent) => {
      'worklet'
      touchUp(stage, event, false)
    },
    onTouchesCancel: (event: GestureTouchEvent) => {
      'worklet'
      touchUp(stage, event, true)
    },
  })

  const layout = ({ nativeEvent }: LayoutChangeEvent): void => {
    const { width, height } = nativeEvent.layout
    size.current = { width, height }
    chart.current?.resize(width, height, PixelRatio.get())
  }

  // The picture changes without React, and a new label is no reason to set the canvas up again
  const canvas = useMemo(
    () => (
      <Canvas style={FILL} pointerEvents="none">
        <Picture picture={stage.picture} />
      </Canvas>
    ),
    [stage],
  )

  return (
    <GestureHandlerRootView style={style ?? FILL}>
      <GestureDetector gesture={gesture}>
        <View
          style={FILL}
          onLayout={layout}
          collapsable={false}
          accessible
          accessibilityRole="image"
          accessibilityLabel={label}
          testID={testID}
        >
          {canvas}
        </View>
      </GestureDetector>
    </GestureHandlerRootView>
  )
}
