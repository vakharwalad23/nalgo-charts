/** How a language writes numbers, times and words, as the chart takes it. */
export interface LocaleDocument {
  numbers: { grouping: 'thousands' | 'indian' | 'none'; group: string; decimal: string }
  words: Record<string, string>
}

/** The numbers and words of a language, such as `de-DE`, with `words` laid over them. */
export function chartLocale(
  language?: string | string[],
  words?: Readonly<Record<string, string>>,
): LocaleDocument
