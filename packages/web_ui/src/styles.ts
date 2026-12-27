import { css, unsafeCSS } from 'lit'

import { layout, sizeProperties } from './data.js'

/** The style of every part. Colors come from custom properties a part sets on itself. */
export const styles = css`
  :host {
    ${unsafeCSS(sizeProperties)}
    --height: var(--nc-size-control);
    display: block;
    box-sizing: border-box;
    color: var(--nc-text);
    font: var(--nc-font-md) / 1.4 var(--nc-font-family, system-ui, sans-serif);
    -webkit-text-size-adjust: 100%;
  }
  :host([data-touch]) {
    --height: var(--nc-size-touch);
  }
  :host([data-touch]) button {
    min-width: var(--height);
  }
  :host([hidden]) {
    display: none;
  }
  *,
  ::before,
  ::after {
    box-sizing: border-box;
  }
  svg {
    display: block;
    flex: none;
  }

  button,
  input,
  select,
  textarea {
    color: inherit;
    font: inherit;
    margin: 0;
  }
  button {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    gap: var(--nc-space-xs);
    min-height: var(--height);
    padding: 0 var(--nc-space-sm);
    border: 0;
    border-radius: var(--nc-radius-xs);
    background: none;
    white-space: nowrap;
    cursor: pointer;
    transition: background-color var(--nc-motion-fast) ease-out;
    touch-action: manipulation;
    -webkit-tap-highlight-color: transparent;
  }
  button.square {
    width: var(--height);
    padding: 0;
    color: var(--nc-muted);
  }
  @media (hover: hover) {
    button:hover:not(:disabled) {
      background-color: var(--nc-field);
    }
  }
  button:active:not(:disabled) {
    background-color: var(--nc-line);
  }
  button[aria-pressed='true'],
  button[aria-current='true'] {
    color: var(--nc-accent-text);
    background-color: var(--nc-accent-soft);
  }
  button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  :focus-visible {
    outline: 2px solid var(--nc-focus);
    outline-offset: -2px;
  }

  button.solid {
    padding: 0 var(--nc-space-md);
    border-radius: var(--nc-radius-sm);
    background-color: var(--nc-field);
    font-weight: 600;
  }
  button.solid[aria-pressed='true'] {
    background-color: var(--nc-accent-soft);
  }
  button.solid.quiet {
    background-color: transparent;
  }
  button.solid.main {
    color: var(--nc-on-accent);
    background-color: var(--nc-accent);
  }
  button.solid.up {
    color: var(--nc-on-up);
    background-color: var(--nc-up);
  }
  button.solid.down {
    color: var(--nc-on-down);
    background-color: var(--nc-down);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--nc-space-xs);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .scroll {
    overflow-x: auto;
    scrollbar-width: none;
  }
  .strong {
    font-weight: 600;
  }
  .muted {
    color: var(--nc-muted);
  }
  .bad {
    color: var(--nc-down-text);
  }
  .small {
    font-size: var(--nc-font-sm);
  }
  .tiny {
    font-size: var(--nc-font-xs);
  }
  .cut {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .number {
    font-variant-numeric: tabular-nums;
  }
  p {
    margin: 0;
  }
  h2 {
    margin: 0;
    font-size: var(--nc-font-lg);
    font-weight: 600;
  }
  h3 {
    margin: var(--nc-space-md) 0 var(--nc-space-xs);
    color: var(--nc-muted);
    font-size: var(--nc-font-sm);
    font-weight: 600;
  }

  .float {
    padding: var(--nc-space-xxs);
    border: 1px solid var(--nc-line);
    border-radius: var(--nc-radius-sm);
    background: var(--nc-raised);
  }
  .tools {
    display: flex;
    align-items: center;
  }

  .menu {
    position: fixed;
    inset: auto;
    flex-direction: column;
    min-width: 180px;
    max-width: min(320px, calc(100vw - 2 * var(--nc-space-sm)));
    max-height: calc(100dvh - 2 * var(--nc-space-sm));
    margin: 0;
    padding: var(--nc-space-xs) 0;
    overflow-y: auto;
    border: 1px solid var(--nc-line);
    border-radius: var(--nc-radius-sm);
    color: var(--nc-text);
    background: var(--nc-raised);
  }
  .menu:popover-open {
    display: flex;
  }
  .menu button {
    justify-content: flex-start;
    gap: var(--nc-space-sm);
    padding: 0 var(--nc-space-md);
    border-radius: 0;
    text-align: start;
    white-space: normal;
  }
  .menu .mark {
    width: var(--nc-size-icon);
    color: var(--nc-accent-text);
  }
  hr {
    width: 100%;
    margin: var(--nc-space-xs) 0;
    border: 0;
    border-top: 1px solid var(--nc-line);
  }

  dialog {
    width: calc(100vw - 2 * var(--nc-space-md));
    max-width: var(--width, ${unsafeCSS(layout.dialog)}px);
    height: fit-content;
    max-height: min(720px, calc(100dvh - 2 * var(--nc-space-md)));
    margin: auto;
    padding: 0;
    border: 1px solid var(--nc-line);
    border-radius: var(--nc-radius-md);
    color: var(--nc-text);
    background: var(--nc-surface);
  }
  dialog[open] {
    display: flex;
    animation: appear var(--nc-motion-medium) ease-out;
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.5);
  }
  dialog.light::backdrop {
    background: rgb(0 0 0 / 0.2);
  }
  dialog.tall {
    height: 680px;
  }
  dialog.half {
    height: 480px;
  }
  dialog.sheet {
    width: 100%;
    max-width: 100%;
    max-height: 75dvh;
    margin-bottom: 0;
    border-width: 1px 0 0;
    border-radius: var(--nc-radius-md) var(--nc-radius-md) 0 0;
  }
  .page {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--nc-space-md);
    min-width: 0;
    padding: var(--nc-space-lg);
  }
  .body {
    flex: 1;
    min-height: 0;
    /* Room for the focus ring of what stands at the edge */
    margin: -2px;
    padding: 2px;
    overflow-y: auto;
  }
  .page > .status {
    flex: none;
    max-height: 80px;
    overflow-y: auto;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--nc-space-sm);
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--nc-space-sm);
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    column-gap: var(--nc-space-lg);
    row-gap: var(--nc-space-xs);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--nc-space-xs);
    color: var(--nc-muted);
    font-size: var(--nc-font-sm);
  }
  input[type='text'],
  input[type='search'],
  select,
  .code {
    width: 100%;
    min-height: var(--height);
    padding: 0 var(--nc-space-sm);
    border: 1px solid var(--nc-edge);
    border-radius: var(--nc-radius-sm);
    color: var(--nc-text);
    background: var(--nc-field);
    font-size: var(--nc-font-md);
  }
  /* Safari keeps its own height on a select it draws itself */
  select {
    padding-right: var(--nc-space-xxl);
    appearance: none;
  }
  .pick {
    position: relative;
  }
  .pick svg {
    position: absolute;
    top: calc(50% - 7px);
    right: var(--nc-space-sm);
    transform: rotate(90deg);
    pointer-events: none;
  }
  /* Smaller text makes a phone zoom into the field */
  :host([data-touch]) input,
  :host([data-touch]) select {
    font-size: var(--nc-font-lg);
  }
  [aria-invalid='true'] {
    border-color: var(--nc-down);
  }
  .check,
  .color {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: var(--nc-space-sm);
    width: 100%;
    min-height: var(--nc-size-touch);
    cursor: pointer;
    text-align: start;
    white-space: normal;
  }
  .color {
    padding: 0;
  }
  input[type='checkbox'] {
    flex: none;
    width: var(--nc-font-lg);
    height: var(--nc-font-lg);
    accent-color: var(--nc-accent);
  }
  input[type='range'] {
    width: 100%;
    min-height: var(--height);
    accent-color: var(--nc-accent);
  }

  .wrap {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--nc-space-xs);
  }
  .bar {
    display: flex;
    align-items: center;
    padding: var(--nc-space-xxs) var(--nc-space-xs);
    border-bottom: 1px solid var(--nc-line);
  }
  .symbol {
    padding: 0 var(--nc-space-sm);
    line-height: var(--height);
  }
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    height: 100%;
    padding: var(--nc-space-xxs);
    overflow-y: auto;
    scrollbar-width: none;
  }
  .rail hr {
    width: var(--nc-size-icon);
    flex: none;
  }
  button.thin {
    padding: 0;
    color: var(--nc-muted);
  }
  button.on {
    color: var(--nc-accent-text);
  }
  button.chip {
    background-color: var(--nc-field);
    font-size: var(--nc-font-sm);
  }
  .grip {
    display: grid;
    flex: none;
    place-items: center;
    width: 20px;
    height: var(--height);
    color: var(--nc-muted);
    cursor: move;
    touch-action: none;
  }
  .note {
    padding: 0 0 0 var(--nc-space-md);
  }
  .notice {
    padding: var(--nc-space-sm) var(--nc-space-md);
    animation: appear var(--nc-motion-medium) ease-out;
  }
  .status {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--nc-space-xs);
  }
  .card {
    padding: var(--nc-space-xs) var(--nc-space-xs) var(--nc-space-md) var(--nc-space-md);
  }
  dl {
    margin: 0 var(--nc-space-xs) var(--nc-space-sm) 0;
  }
  dd {
    margin: 0;
  }
  .orders {
    padding: var(--nc-space-xs) var(--nc-space-sm);
    border-top: 1px solid var(--nc-line);
  }
  input.quantity {
    width: 96px;
    text-align: end;
  }
  .entry {
    min-height: var(--nc-size-touch);
  }

  .phone {
    display: grid;
    grid-auto-columns: minmax(var(--nc-size-touch), 1fr);
    grid-auto-flow: column;
    overflow: auto hidden;
    scrollbar-width: none;
    border-top: 1px solid var(--nc-line);
    background: var(--nc-surface);
  }
  button.face {
    flex-direction: column;
    gap: var(--nc-space-xxs);
    height: 52px;
    padding: 0;
  }
  .face .tiny {
    max-width: 100%;
    color: var(--nc-muted);
  }
  .face.on .tiny {
    color: inherit;
  }
  .picture {
    display: flex;
    align-items: center;
    gap: var(--nc-space-xxs);
    height: 22px;
  }

  .frame {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--nc-ground);
  }
  .middle {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  nalgo-chart-rail {
    flex: none;
    border-right: 1px solid var(--nc-line);
  }
  .chart {
    position: relative;
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }
  .drawn,
  .drawn > div,
  .cover {
    position: absolute;
    inset: 0;
  }
  .cover {
    background: var(--nc-ground);
  }
  .vacancy {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--nc-space-sm);
    padding: var(--nc-space-lg);
    text-align: center;
  }
  nalgo-chart-drawing-bar {
    position: absolute;
    top: 0;
    left: 0;
    max-width: calc(100% - 2 * var(--nc-space-xs));
  }
  nalgo-chart-pattern {
    position: absolute;
    top: var(--nc-space-sm);
    right: 80px;
    width: 260px;
  }
  nalgo-chart-status {
    position: absolute;
    right: var(--nc-space-sm);
    bottom: var(--nc-size-touch);
    left: var(--nc-space-sm);
    pointer-events: none;
  }
  .status > * {
    pointer-events: auto;
  }
  .small-screen nalgo-chart-pattern {
    top: auto;
    right: var(--nc-space-sm);
    bottom: var(--nc-size-touch);
    left: var(--nc-space-sm);
    width: auto;
  }
  .corner {
    position: absolute;
    right: 0;
    bottom: 0;
  }
  .corner.left {
    right: auto;
    left: 0;
  }

  .palettes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: var(--nc-space-sm);
  }
  button.palette {
    position: relative;
    align-items: flex-start;
    height: 88px;
    padding: var(--nc-space-sm);
    overflow: hidden;
    border: 1px solid var(--nc-edge);
    border-radius: var(--nc-radius-sm);
    font-size: var(--nc-font-xs);
  }
  button.palette[aria-pressed='true'] {
    border: 2px solid var(--nc-focus);
  }
  .palette > .grow {
    position: relative;
  }
  .behind {
    position: absolute;
    inset: 0;
  }
  .ticked {
    position: absolute;
    right: var(--nc-space-sm);
    bottom: var(--nc-space-sm);
  }

  .waiting {
    height: 160px;
  }
  .code {
    --line: 20px;
    display: flex;
    gap: var(--nc-space-sm);
    padding: var(--nc-space-sm);
    font:
      var(--nc-font-sm) / var(--line) ui-monospace,
      Menlo,
      Consolas,
      monospace;
  }
  .code:focus-within {
    outline: 2px solid var(--nc-focus);
    outline-offset: -2px;
  }
  .lines {
    color: var(--nc-muted);
    text-align: end;
  }
  .lines .bad {
    color: var(--nc-down-text);
  }
  :host textarea {
    flex: 1;
    min-width: 0;
    padding: 0;
    overflow: auto hidden;
    border: 0;
    outline: 0;
    background: none;
    /* A larger size on touch would leave the numbers beside other lines */
    font: inherit;
    resize: none;
  }

  /* While the chart fills the window; the page's own rules for its size must not win */
  :host(:popover-open) {
    position: fixed !important;
    inset: 0 !important;
    width: 100vw !important;
    max-width: none !important;
    height: 100dvh !important;
    max-height: none !important;
    margin: 0 !important;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom)
      env(safe-area-inset-left) !important;
    overflow: hidden;
    border: 0 !important;
    background: var(--nc-ground);
  }

  .swatches {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
  }
  .swatches button {
    padding: 0;
  }
  .swatches button[aria-pressed='true'] {
    background: none;
  }
  .skeleton {
    fill: var(--nc-field);
    /* It rests after a minute, so a chart that never loads stops painting */
    animation: breathe 1.5s ease-in-out 40 alternate;
  }
  @keyframes breathe {
    to {
      opacity: 0.45;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    *,
    ::before,
    ::after {
      animation: none !important;
      transition: none !important;
    }
  }
`
