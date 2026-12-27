// Stops a release that nobody tried where no test runs, or whose libraries are not the listed ones.
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createRequire } from 'node:module'
import { pageProblems } from './android-pages.mjs'

const { wrongLibraries } = createRequire(import.meta.url)(
  '../packages/react_native/check-libraries.cjs',
)

const BY_HAND = ['Windows library', 'iPhone simulator', 'Android emulator']

/** What docs/release.md still lacks for `version`. A tick counts only with the day it was tried. */
export function openChecks(text, version) {
  const [, section] = text.split(`\n## Tried by hand for ${version}\n`)
  if (section === undefined) {
    return [`docs/release.md has no "Tried by hand for ${version}"`]
  }
  const lines = section.split('\n## ')[0].split('\n')
  return BY_HAND.filter(
    (name) =>
      !lines.some((line) => line.startsWith(`- [x] ${name}: `) && /\d{4}-\d\d-\d\d/.test(line)),
  ).map((name) => `not tried by hand for ${version}: ${name}`)
}

/** Which files in `folder` are missing or are not the ones `list` holds the hashes of. */
export function libraryProblems(folder, list, version) {
  const wrong =
    list.version === version ? [] : [`the libraries are of ${list.version}, not ${version}`]
  for (const [name, hash] of Object.entries(list.sha256)) {
    const file = join(folder, name)
    if (!existsSync(file)) {
      wrong.push(`missing library: ${name}`)
    } else if (createHash('sha256').update(readFileSync(file)).digest('hex') !== hash) {
      wrong.push(`not the library in libraries.json: ${name}`)
    }
  }
  return wrong
}

/** What is wrong with the libraries inside the React Native package, made from those in `folder`. */
export function reactNativeProblems(folder, from) {
  const wrong = wrongLibraries(folder).map((one) => `React Native package: ${one}`)
  if (wrong.length > 0) return wrong
  const inside = { 'arm64-v8a': 'aarch64-linux-android', x86_64: 'x86_64-linux-android' }
  return Object.entries(inside).flatMap(([kind, target]) => {
    const file = `android/src/main/jniLibs/${kind}/libnalgo_charts_ffi.so`
    const released = readFileSync(join(from, `nalgo_charts_ffi-${target}.so`))
    return readFileSync(join(folder, file)).equals(released)
      ? []
      : [`React Native package: ${file} is not of this release`]
  })
}

if (import.meta.main) {
  const version = JSON.parse(readFileSync('packages/web/package.json', 'utf8')).version
  const problems = openChecks(readFileSync('docs/release.md', 'utf8'), version)
  const list = 'packages/flutter/libraries.json'
  if (existsSync(list) && existsSync('dist/libraries')) {
    problems.push(
      ...libraryProblems('dist/libraries', JSON.parse(readFileSync(list, 'utf8')), version),
    )
    problems.push(...pageProblems('dist/libraries'))
    problems.push(...reactNativeProblems('packages/react_native', 'dist/libraries'))
  } else {
    problems.push('no native libraries: run make libraries')
  }
  problems.forEach((problem) => console.error(problem))
  process.exitCode = problems.length ? 1 : 0
}
