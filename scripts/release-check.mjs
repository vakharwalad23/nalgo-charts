// Stops a release that nobody tried where no test runs, or whose libraries are not the listed ones.
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pageProblems } from './android-pages.mjs'

const BY_HAND = ['Windows library', 'iPhone simulator', 'Android phone']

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

if (import.meta.main) {
  const version = JSON.parse(readFileSync('packages/web/package.json', 'utf8')).version
  const problems = openChecks(readFileSync('docs/release.md', 'utf8'), version)
  const list = 'packages/flutter/libraries.json'
  if (existsSync(list) && existsSync('dist/libraries')) {
    problems.push(
      ...libraryProblems('dist/libraries', JSON.parse(readFileSync(list, 'utf8')), version),
    )
    problems.push(...pageProblems('dist/libraries'))
  } else {
    problems.push('no native libraries: run make libraries')
  }
  problems.forEach((problem) => console.error(problem))
  process.exitCode = problems.length ? 1 : 0
}
