// Which results are clearly worse than saved ones

// Runs of one build differ by up to 4 percent, and the clock steps by 0.04 microseconds
const SLOWER = 1.1
const STEP_US = 0.05
// A large load asks the system for fresh memory, and the same code took up to 15 percent longer at another hour
const SLOWER_LOAD = 1.2
const LARGE_LOAD = /^native \w+ \d{5,} load$/
// What the rules allow a change to add without a word
const GZIP_BYTES = 2048

const TIMES = ['p50']
const kinds = [
  [
    'times',
    (was, now, name) => {
      const slower = LARGE_LOAD.test(name) ? SLOWER_LOAD : SLOWER
      return TIMES.some((key) => now[key] > was[key] * slower + STEP_US)
    },
  ],
  ['allocations', (was, now) => now.count > was.count + 0.5],
  ['sizes', (was, now) => now.gzip > was.gzip + GZIP_BYTES],
]

/** The names of what is clearly worse in `now`, or gone from it. */
export const worse = (was, now) =>
  kinds.flatMap(([kind, bad]) =>
    Object.entries(was[kind])
      .filter(([name, figure]) => !now[kind][name] || bad(figure, now[kind][name], name))
      .map(([name]) => `${kind} ${name}`),
  )

/** The better of two runs, figure by figure. */
export const best = (a, b) => ({
  ...a,
  times: Object.fromEntries(
    Object.entries(a.times).map(([name, one]) => {
      const other = b.times[name]
      return [name, other && other.p50 < one.p50 ? other : one]
    }),
  ),
})
