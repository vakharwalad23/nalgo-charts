// Writes the third-party page of a package that holds the compiled engine: the repository's own page,
// then every crate inside the web modules or the native libraries with its license text
import { execFileSync } from 'node:child_process'
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const ENGINE = ['nalgo-charts-ffi', 'nalgo-charts-lang-wasm']
const FONT = 'crates/nalgo-charts-scene/fonts/OFL.txt'

const cargo = (...args) =>
  execFileSync('cargo', [...args, '--locked'], { encoding: 'utf8', maxBuffer: 1 << 28 })

/** The file to quote: of two licenses to choose from, MIT is the shorter one. */
export function licenseFile(names) {
  const licenses = names.filter((name) => /^(licen[cs]e|copying|unlicense)/i.test(name)).sort()
  return licenses.find((name) => /mit/i.test(name)) ?? licenses[0]
}

/** The names and versions `cargo tree` lists, each once, without the crates of this project. */
export function linked(tree) {
  const names = tree
    .split('\n')
    .map((line) => line.split(' ').slice(0, 2).join(' '))
    .filter((name) => name && !name.startsWith('nalgo-charts'))
  return [...new Set(names)].sort()
}

const page = () => {
  const tree = ENGINE.flatMap((name) => ['-p', name])
  const flags = ['-e', 'normal,no-proc-macro', '--target', 'all', '--prefix', 'none']
  const crates = linked(cargo('tree', ...tree, ...flags, '--format', '{p}'))
  const { packages } = JSON.parse(cargo('metadata', '--format-version', '1'))
  const parts = crates.map((name) => {
    const found = packages.find((one) => `${one.name} v${one.version}` === name)
    const folder = dirname(found.manifest_path)
    const file = licenseFile(readdirSync(folder))
    if (!file) throw new Error(`${name} has no license file`)
    const text = readFileSync(join(folder, file), 'utf8').trimEnd()
    return `### ${found.name} ${found.version}\n\n${found.repository}, ${found.license}\n\n\`\`\`text\n${text}\n\`\`\`\n`
  })
  return [
    readFileSync('THIRD_PARTY.md', 'utf8'),
    `## The license of Anek Latin\n\n\`\`\`text\n${readFileSync(FONT, 'utf8').trimEnd()}\n\`\`\`\n`,
    '## Crates inside the web modules and the native libraries\n',
    ...parts,
  ].join('\n')
}

if (import.meta.main) {
  const text = page()
  for (const folder of process.argv.slice(2)) {
    mkdirSync(folder, { recursive: true })
    writeFileSync(join(folder, 'THIRD_PARTY.md'), text)
  }
}
