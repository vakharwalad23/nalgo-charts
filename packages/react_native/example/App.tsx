import AsyncStorage from '@react-native-async-storage/async-storage'
import { NalgoChart, type Chart, type ChartState } from 'nalgo-charts-react-native'
import { useEffect, useMemo, useRef, useState } from 'react'
import { Pressable, ScrollView, StatusBar, StyleSheet, Text, View } from 'react-native'
import { SafeAreaProvider, SafeAreaView } from 'react-native-safe-area-context'

import { MENUS, orderAt, type Screen } from './menus'
import { barsOf, priceAt } from './prices'

const KEY = 'chart'
const START: Screen = { options: { timeframe: '5m' }, count: 1000, charts: 1 }

interface Saved {
  screen: Screen
  chart: ChartState | null
}

/** A chart with a button for each thing it does. */
export default function App() {
  const [saved, setSaved] = useState<Saved>()
  useEffect(() => {
    AsyncStorage.getItem(KEY)
      .then((text) => setSaved(text ? JSON.parse(text) : { screen: START, chart: null }))
      .catch(() => setSaved({ screen: START, chart: null }))
  }, [])
  return <SafeAreaProvider>{saved && <Example saved={saved} />}</SafeAreaProvider>
}

function Example({ saved }: { saved: Saved }) {
  const [screen, setScreen] = useState(saved.screen)
  const [menu, setMenu] = useState('Type')
  const [said, say] = useState('Loading')
  const charts = useRef(new Map<number, Chart>())
  const state = useRef(saved.chart)
  const { options, count } = screen
  const bars = useMemo(() => barsOf(options.timeframe, count), [options.timeframe, count])
  const dark = options.theme !== 'light'
  const color = dark ? '#c8cdd5' : '#22262d'

  // Trades reach the chart without React
  useEffect(() => {
    const timer = setInterval(() => {
      const time = Date.now()
      for (const chart of charts.current.values()) {
        chart.tick(time, priceAt(time), 1)
        chart.compare.tick('other', time, priceAt(time, 1))
      }
    }, 100)
    return () => clearInterval(timer)
  }, [])

  // What the reader did is written once a second at most
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const save = () => {
    timer.current ??= setTimeout(() => {
      timer.current = undefined
      state.current = charts.current.get(0)?.saveState() ?? state.current
      AsyncStorage.setItem(KEY, JSON.stringify({ screen, chart: state.current })).catch(() => {})
    }, 1000)
  }
  useEffect(save, [screen])

  const press = async (label: string) => {
    const chart = charts.current.get(0)
    if (!chart) return
    try {
      const change = await MENUS[menu]?.[label]?.(chart, screen)
      if (change) setScreen({ ...screen, ...change })
      say(`${label} done`)
    } catch (error) {
      say(`${error}`)
    }
  }

  const ready = async (index: number, chart: Chart) => {
    charts.current.set(index, chart)
    if (index > 0) return
    if (state.current) await chart.restoreState(state.current)
    say('Ready')
  }

  const row = (labels: string[], onPress: (label: string) => void, chosen?: string) => (
    <ScrollView horizontal showsHorizontalScrollIndicator={false} style={styles.row}>
      {labels.map((label) => (
        <Pressable
          key={label}
          accessibilityRole="button"
          accessibilityLabel={label}
          onPress={() => onPress(label)}
          style={styles.button}
        >
          <Text style={{ color, fontWeight: label === chosen ? '700' : '400' }}>{label}</Text>
        </Pressable>
      ))}
    </ScrollView>
  )

  return (
    <SafeAreaView style={[styles.page, { backgroundColor: dark ? '#12151a' : '#ffffff' }]}>
      <StatusBar barStyle={dark ? 'light-content' : 'dark-content'} />
      {row(Object.keys(MENUS), setMenu, menu)}
      {row(Object.keys(MENUS[menu] ?? {}), press)}
      <Text testID="said" style={[styles.said, { color }]}>
        {said}
      </Text>
      <View style={styles.charts}>
        {Array.from({ length: screen.charts }, (_, index) => (
          <NalgoChart
            key={index}
            {...options}
            bars={bars}
            label={`ACME, ${options.timeframe}`}
            testID={`chart-${index}`}
            style={screen.charts === 1 ? styles.one : styles.quarter}
            onReady={(chart) => ready(index, chart)}
            onError={(error) => say(`${error}`)}
            events={{
              stateChanged: save,
              alertFired: ({ price }) => say(`The alert at ${price} fired`),
              alertMoved: ({ price }) => say(`Alert moved to ${price}`),
              lineDropped: ({ to }) => {
                charts.current.get(index)?.trading.setLines(orderAt(to))
                say(`Order moved to ${to}`)
              },
              lineButton: () => {
                charts.current.get(index)?.trading.setLines([])
                say('Order cancelled')
              },
              drawingSelected: ({ id }) =>
                say(id ? 'A drawing is selected' : 'No drawing is selected'),
            }}
          />
        ))}
      </View>
    </SafeAreaView>
  )
}

const styles = StyleSheet.create({
  page: { flex: 1 },
  row: { flexGrow: 0 },
  button: { minHeight: 44, justifyContent: 'center', paddingHorizontal: 12 },
  said: { paddingHorizontal: 12, paddingBottom: 6 },
  charts: { flex: 1, flexDirection: 'row', flexWrap: 'wrap' },
  one: { width: '100%', height: '100%' },
  quarter: { width: '50%', height: '50%' },
})
