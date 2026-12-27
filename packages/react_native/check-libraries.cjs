// Stops the build of an app when a library of the engine is missing or is not the one of this release.
// `pod install` and Gradle run it. It takes the start of the paths to look at, all without one.

const { createHash } = require('node:crypto')
const { existsSync, readFileSync } = require('node:fs')
const { join } = require('node:path')

const wrongLibraries = (folder, start = '') => {
  const list = join(folder, 'libraries.json')
  if (!existsSync(list)) return ['libraries.json is missing']
  const { sha256 } = JSON.parse(readFileSync(list, 'utf8'))
  const names = Object.keys(sha256).filter((name) => name.startsWith(start))
  if (names.length === 0) return [`no library for ${start}`]
  return names.flatMap((name) => {
    const file = join(folder, name)
    if (!existsSync(file)) return [`${name} is missing`]
    const hash = createHash('sha256').update(readFileSync(file)).digest('hex')
    return hash === sha256[name] ? [] : [`${name} has another hash than this release`]
  })
}

module.exports = { wrongLibraries }

if (require.main === module) {
  const wrong = wrongLibraries(__dirname, process.argv[2])
  if (wrong.length > 0) {
    console.error(`nalgo-charts-react-native: ${wrong.join(', ')}. Install the package again.`)
    process.exit(1)
  }
}
