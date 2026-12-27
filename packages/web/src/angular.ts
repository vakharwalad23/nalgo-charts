import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  effect,
  ElementRef,
  inject,
  input,
  output,
} from '@angular/core'

import type { Chart } from './chart.js'
import type { MountedChart } from './follow.js'
import { mountChart, type ChartProps } from './mount.js'

/** A chart as an Angular component, as large as its element. */
@Component({
  selector: 'nalgo-chart',
  template: '',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '[style.display]': '"block"' },
})
export class NalgoChart {
  /** Every option. */
  readonly options = input<ChartProps>({})
  /** Hands over the chart once it is there; call `tick` on it for trades. */
  readonly ready = output<Chart>()
  /** Fires when the chart cannot be made. */
  readonly failed = output<unknown>()

  constructor() {
    const { nativeElement } = inject<ElementRef<HTMLElement>>(ElementRef)
    let mounted: MountedChart<ChartProps> | null = null
    const all = (): ChartProps => {
      const options = this.options()
      return {
        ...options,
        onReady: (chart) => {
          options.onReady?.(chart)
          this.ready.emit(chart)
        },
        onError: (error) => {
          options.onError?.(error)
          this.failed.emit(error)
        },
      }
    }
    // Never runs on a server
    afterNextRender(() => {
      mounted = mountChart(nativeElement, all())
    })
    effect(() => {
      // Read first: an effect follows only the signals its last run has read
      const next = all()
      mounted?.update(next)
    })
    inject(DestroyRef).onDestroy(() => mounted?.destroy())
  }
}
