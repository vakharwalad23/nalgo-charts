'use client'

import { createElement, useEffect, useRef, type CSSProperties, type ReactElement } from 'react'

import type { MountedChart } from './follow.js'
import { mountChart, type ChartProps } from './mount.js'

/** Every option of a chart, and the class and style of the element around it. */
export interface NalgoChartProps extends ChartProps {
  className?: string
  /** Fills its parent when left out. */
  style?: CSSProperties
}

const FILL: CSSProperties = { width: '100%', height: '100%' }

/** A chart as a React component. For trades, call `tick` on the chart `onReady` hands over. */
export const NalgoChart = ({ className, style, ...props }: NalgoChartProps): ReactElement => {
  const box = useRef<HTMLDivElement>(null)
  const mounted = useRef<MountedChart<ChartProps> | null>(null)
  const latest = useRef<ChartProps>(props)

  // Runs before the one below on the first render, so the chart starts with the present properties
  useEffect(() => {
    latest.current = props
    mounted.current?.update(props)
  })
  useEffect(() => {
    if (!box.current) return
    const chart = mountChart(box.current, latest.current)
    mounted.current = chart
    return () => {
      mounted.current = null
      chart.destroy()
    }
  }, [])

  return createElement('div', { ref: box, className, style: style ?? FILL })
}
