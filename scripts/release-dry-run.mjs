// Packages everything a release publishes, installs it into empty projects and draws a chart with each.
// Nothing leaves this machine. Names of parts, such as `npm`, try only those. Run through `make release-dry-run`, which builds the packages first
import { execFile, spawn } from 'node:child_process'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import os from 'node:os'
import path from 'node:path'
import { promisify } from 'node:util'

const root = path.join(import.meta.dirname, '..')
const out = path.join(root, 'build/dry-run')
const UNPUBLISHED = 'nalgo-charts-lang-wasm'
const VITE = 'vite@8.4.6'
const PORT = 4182

const execute = promisify(execFile)
const run = (command, args, cwd = root, env = {}) =>
  execute(command, args, { cwd, env: { ...process.env, ...env }, maxBuffer: 1 << 28 })
const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, text)
}

/** The first code block of a language in a page: what the project below runs is what the page says. */
export function sample(page, language) {
  const found = new RegExp(`^\`\`\`${language}[^\\n]*\\n([\\s\\S]*?)^\`\`\``, 'm').exec(page)
  if (!found) throw new Error(`no ${language} sample`)
  return found[1]
}

/** The files `pub publish --dry-run` says it would send, from the tree it prints. */
export function filesOf(printed) {
  const at = []
  const files = []
  for (const line of printed.split('\n')) {
    const found = /^((?:[^\w\s] {3}| {4})*)[^\w\s]{3} (.+?)( \(<?\d+ [KMG]?B\))?$/.exec(line)
    if (!found) continue
    const depth = found[1].length / 4
    at.length = depth
    at.push(found[2])
    if (found[3]) files.push(at.join('/'))
  }
  return files
}

const read = (file) => fs.readFileSync(path.join(root, file), 'utf8')

const crates = async () => {
  await run('cargo', ['package', '--workspace', '--exclude', UNPUBLISHED, '--locked'])
  const version = /^version = "(.*)"/m.exec(read('Cargo.toml'))[1]
  const names = fs.readdirSync(path.join(root, 'crates')).filter((name) => name !== UNPUBLISHED)
  const unpacked = path.join(out, 'crates')
  fs.mkdirSync(unpacked)
  for (const name of names) {
    const file = path.join(root, 'target/package', `${name}-${version}.crate`)
    await run('tar', ['-xzf', file, '-C', unpacked])
  }
  const app = path.join(out, 'rust')
  const patches = names.map((name) => `${name} = { path = "../crates/${name}-${version}" }`)
  write(
    path.join(app, 'Cargo.toml'),
    `[package]\nname = "first"\nedition = "2024"\n\n[dependencies]\n` +
      `nalgo-charts = { version = "${version}", features = ["svg"] }\n\n` +
      `[workspace]\n\n[patch.crates-io]\n${patches.join('\n')}\n`,
  )
  write(path.join(app, 'src/main.rs'), sample(read('README.md'), 'rust'))
  await run('cargo', ['run', '--quiet'], app, {
    CARGO_TARGET_DIR: path.join(root, 'target/dry-run'),
  })
  const bars = fs.readFileSync(path.join(app, 'chart.svg'), 'utf8').split('<rect ').length
  if (bars < 100) throw new Error('the Rust chart is empty')
  return `${names.length} crates`
}

// What the pages of the samples have around them
const PAGE = (body) => `<!doctype html>
<html lang="en">
  <meta charset="utf-8" />
  <title>First chart</title>
  <link rel="stylesheet" href="/page.css" />
  ${body}
  <script type="module" src="/BODY.js"></script>
</html>
`
const CSS = 'body { margin: 0 }\n#chart, nalgo-chart-deck { display: block; height: 500px }\n'
const BARS = `window.loadBars = async (id, timeframe, before) => before ? [] : Array.from({ length: 200 }, (_, i) => ({
  time: 1767225600000 + i * 60000, open: 100 + (i % 7), high: 109, low: 98, close: 100 + (i % 5),
}))
`

// Whether the package can be published, and it packed into a folder
const pack = async (folder, to) => {
  const from = path.join(root, folder)
  const said = await run('npm', ['publish', '--dry-run', '--ignore-scripts'], from)
  const wrong = said.stderr.split('\n').filter((line) => line.startsWith('npm warn publish'))
  if (wrong.length > 0) throw new Error(wrong.join('\n'))
  const packed = await run('npm', ['pack', '--silent', '--pack-destination', to], from)
  return path.join(to, packed.stdout.trim())
}

const browserOf = () =>
  createRequire(path.join(root, 'packages/web/package.json'))('@playwright/test').chromium.launch()

const npm = async () => {
  const app = path.join(out, 'web')
  fs.mkdirSync(app)
  const packed = []
  for (const folder of ['packages/web', 'packages/web_ui']) packed.push(await pack(folder, app))
  write(path.join(app, 'package.json'), '{ "name": "first", "private": true, "type": "module" }\n')
  await run('npm', ['install', '--no-audit', '--no-fund', ...packed, VITE], app)

  write(path.join(app, 'page.css'), CSS)
  const pages = {
    chart: ['<div id="chart"></div>', sample(read('README.md'), 'js')],
    controls: [
      '<nalgo-chart-deck></nalgo-chart-deck>',
      `import './bars.js'\n${sample(read('packages/web_ui/README.md'), 'js')}`,
    ],
  }
  write(path.join(app, 'bars.js'), BARS)
  for (const [name, [body, code]] of Object.entries(pages)) {
    write(path.join(app, `${name}.html`), PAGE(body).replace('BODY', name))
    write(path.join(app, `${name}.js`), code)
  }
  const inputs = Object.keys(pages).map((name) => `${name}.html`)
  write(
    path.join(app, 'vite.config.js'),
    `export default { build: { target: 'es2022', rolldownOptions: { input: ${JSON.stringify(inputs)} } } }\n`,
  )
  await run('npx', ['--no-install', 'vite', 'build'], app)

  const server = spawn(process.execPath, [path.join(root, 'packages/web/test/server.mjs')], {
    env: { ...process.env, ROOT: path.join(app, 'dist'), PORT: String(PORT) },
  })
  const browser = await browserOf()
  try {
    for (const name of Object.keys(pages)) {
      const page = await browser.newPage({ viewport: { width: 900, height: 500 } })
      const wrong = []
      page.on('pageerror', (error) => wrong.push(error.message))
      page.on('console', (one) => one.type() === 'error' && wrong.push(one.text()))
      const address = `http://127.0.0.1:${PORT}/${name}.html`
      await page.goto(address).catch(() => page.waitForTimeout(500).then(() => page.goto(address)))
      await page.locator('canvas').first().waitFor()
      await page.waitForTimeout(500)
      const file = path.join(out, `${name}.png`)
      await page.screenshot({ path: file })
      const missing = wrong.filter((text) => !text.includes('favicon'))
      if (missing.length > 0) throw new Error(`${name}: ${missing.join('\n')}`)
      if (fs.statSync(file).size < 8_000) throw new Error(`the web page ${name} is empty`)
    }
  } finally {
    await browser.close()
    server.kill()
  }
  return '2 npm packages'
}

// How much of a picture of a phone, below its status bar, has the color of a candle
const colored = async (page, file) =>
  page.evaluate(
    async (address) => {
      const image = await createImageBitmap(await (await fetch(address)).blob())
      const canvas = new OffscreenCanvas(image.width, image.height)
      const context = canvas.getContext('2d')
      context.drawImage(image, 0, 0)
      const top = Math.round(image.height / 10)
      const { data } = context.getImageData(0, top, image.width, image.height - top)
      let count = 0
      for (let i = 0; i < data.length; i += 4) {
        const [r, g, b] = [data[i], data[i + 1], data[i + 2]]
        if (Math.max(r, g, b) - Math.min(r, g, b) > 60) count += 1
      }
      return count
    },
    `data:image/png;base64,${fs.readFileSync(file).toString('base64')}`,
  )

// The projects stand outside this folder, so nothing in it can stand in for what the package lacks
const reactNative = async () => {
  const work = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'nalgo-dry-run-')))
  const packed = await pack('packages/react_native', work)
  const guide = read('docs/react-native.md')
  const code = sample(read('README.md'), 'jsx')
  const command = /^npm install nalgo-charts-react-native (.*)$/m.exec(guide)[1].split(' ')
  const native = JSON.parse(read('packages/react_native/package.json')).devDependencies[
    'react-native'
  ]
  const npmInstall = ['install', '--no-audit', '--no-fund', '--install-links']

  const plain = async () => {
    const app = path.join(work, 'First')
    const cli = ['--yes', '@react-native-community/cli@latest', 'init', 'First']
    await run('npx', [...cli, '--version', native, '--skip-install', '--skip-git-init'], work)
    await run('npm', [...npmInstall, packed, ...command], app)
    write(path.join(app, 'babel.config.js'), sample(guide, 'js'))
    write(path.join(app, 'App.tsx'), code)
    return app
  }
  const expo = async () => {
    const app = path.join(work, 'second')
    const made = ['--yes', 'create-expo-app@latest', 'second', '--template', 'blank', '--yes']
    await run('npx', made, work, { CI: '1' })
    await run('npx', ['expo', 'install', ...command, 'expo-dev-client'], app, { CI: '1' })
    await run('npm', [...npmInstall, packed], app)
    const file = path.join(app, 'app.json')
    const config = JSON.parse(fs.readFileSync(file, 'utf8'))
    config.expo.plugins = [
      ...(config.expo.plugins ?? []),
      ...JSON.parse(sample(guide, 'json')).expo.plugins,
    ]
    config.expo.ios = { ...config.expo.ios, bundleIdentifier: 'org.example.second' }
    write(file, JSON.stringify(config))
    write(path.join(app, 'App.js'), code)
    await run('npx', ['expo', 'prebuild', '--no-install', '--platform', 'ios'], app, { CI: '1' })
    return app
  }
  const build = async (name, making) => {
    const log = path.join(out, `${name}.log`)
    const { stdout } = await run('scripts/react-native-ios.sh', [await making(), log])
    return stdout.trim()
  }
  const apps = {
    react_native: await build('react_native', plain),
    expo: await build('expo', expo),
  }

  const simctl = async (...args) => (await run('xcrun', ['simctl', ...args])).stdout
  const { devices } = JSON.parse(await simctl('list', 'devices', 'available', '-j'))
  const [runtime, kind] = Object.entries(devices)
    .flatMap(([system, all]) => all.map((one) => [system, one.deviceTypeIdentifier]))
    // Not one that folds, which has two displays to take a picture of
    .filter(([, type]) => /\.iPhone-\d+-Pro$/.test(type))
    .at(-1)
  const phone = (await simctl('create', 'nalgo-dry-run', kind, runtime)).trim()
  const browser = await browserOf()
  try {
    await simctl('bootstatus', phone, '-b')
    const page = await browser.newPage()
    for (const [name, app] of Object.entries(apps)) {
      const plist = path.join(app, 'Info.plist')
      const asked = ['-c', 'Print CFBundleIdentifier', plist]
      const id = (await run('/usr/libexec/PlistBuddy', asked)).stdout.trim()
      await simctl('install', phone, app)
      const file = path.join(out, `${name}.png`)
      const end = Date.now() + 120_000
      let runs = false
      do {
        if (Date.now() > end) throw new Error(`${name} ${runs ? 'drew no candle' : 'did not run'}`)
        // A simulator that was just made refuses to start an app for a while; one that runs stays as it is
        await simctl('launch', phone, id).catch(() => {})
        await new Promise((done) => setTimeout(done, 5_000))
        await simctl('io', phone, 'screenshot', file)
        // The icons of a home screen have colors too, so the picture counts only while the app runs
        runs = (await simctl('spawn', phone, 'launchctl', 'list')).includes(`:${id}[`)
      } while (!runs || (await colored(page, file)) < 1_000)
      // Gone, so the next picture cannot be of this one
      await simctl('uninstall', phone, id)
    }
  } finally {
    await browser.close()
    await run('xcrun', ['simctl', 'delete', phone])
    fs.rmSync(work, { recursive: true, force: true })
  }
  return 'the React Native package'
}

const pub = async () => {
  const names = { nalgo_charts: 'packages/flutter', nalgo_charts_ui: 'packages/flutter_ui' }
  for (const [name, folder] of Object.entries(names)) {
    const from = path.join(root, folder)
    const said = await run('flutter', ['pub', 'publish', '--dry-run'], from)
    const files = filesOf(`${said.stdout}\n${said.stderr}`)
    for (const wanted of ['pubspec.yaml', 'LICENSE', 'README.md', 'CHANGELOG.md']) {
      if (!files.includes(wanted)) throw new Error(`${name} would go without ${wanted}`)
    }
    for (const file of files) {
      const to = path.join(out, name, file)
      fs.mkdirSync(path.dirname(to), { recursive: true })
      fs.copyFileSync(path.join(from, file), to)
    }
  }
  const app = path.join(out, 'first_chart')
  await run('flutter', ['create', '--empty', '--platforms', 'macos', app])
  const pubspec = path.join(app, 'pubspec.yaml')
  const paths = Object.keys(names).map((name) => `  ${name}:\n    path: ../${name}\n`)
  const text = fs.readFileSync(pubspec, 'utf8')
  fs.writeFileSync(
    pubspec,
    text.replace(/^dependencies:\n/m, `dependencies:\n${paths.join('')}`) +
      `\ndependency_overrides:\n${paths[0]}` +
      // The release on GitHub is not there yet, so the build takes the libraries it will hold
      '\nhooks:\n  user_defines:\n    nalgo_charts:\n      libraries: ../../../dist/libraries/\n',
  )
  write(path.join(app, 'lib/main.dart'), sample(read('README.md'), 'dart'))
  write(
    path.join(app, 'test/chart_test.dart'),
    `import 'package:first_chart/main.dart' as app;
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

void main() {
  testWidgets('the first chart', (tester) async {
    await tester.runAsync(app.main);
    await tester.pumpAndSettle();
    await expectLater(find.byType(ChartView), matchesGoldenFile('../../flutter.png'));
  });

  testWidgets('the controls', (tester) async {
    final deck = ChartDeck(
      source: ChartSource(
        bars: (symbol, timeframe, {before}) async => ChartHistory(packBars([
          for (var i = 0; i < 200; i++)
            ChartBar(
              time: DateTime.utc(2026).add(Duration(minutes: i)),
              open: 100.0 + i % 7,
              high: 109,
              low: 98,
              close: 100.0 + i % 5,
            ),
        ])),
      ),
      symbol: const ChartSymbol(id: 'acme', label: 'ACME'),
    );
    await tester.pumpWidget(MaterialApp(home: Scaffold(body: ChartDeckView(deck: deck))));
    await tester.runAsync(() => Future<void>.delayed(const Duration(seconds: 1)));
    await tester.pump(const Duration(seconds: 1));
    await expectLater(find.byType(ChartDeckView), matchesGoldenFile('../../flutter_controls.png'));
    await tester.pumpWidget(const SizedBox());
    deck.dispose();
  });
}
`,
  )
  await run('flutter', ['test', '--update-goldens'], app)
  for (const name of ['flutter', 'flutter_controls']) {
    const { size } = fs.statSync(path.join(out, `${name}.png`))
    if (size < 3_000) throw new Error(`the Flutter picture ${name} is empty`)
  }
  return '2 pub.dev packages'
}

if (import.meta.main) {
  fs.rmSync(out, { recursive: true, force: true })
  fs.mkdirSync(out, { recursive: true })
  const all = { crates, npm, pub, 'react-native': reactNative }
  const chosen = process.argv.slice(2)
  const parts = Object.fromEntries(
    Object.entries(all).filter(([name]) => chosen.length === 0 || chosen.includes(name)),
  )
  const done = await Promise.allSettled(Object.values(parts).map((part) => part()))
  done.forEach(({ status, value, reason }, i) => {
    if (status === 'fulfilled') console.log(`${value}: packed, installed and drawn`)
    else {
      const said = [reason.message, reason.stdout, reason.stderr].filter(Boolean).join('\n')
      console.error(`${Object.keys(parts)[i]} failed: ${said.slice(-4000)}`)
      process.exitCode = 1
    }
  })
  console.log(`The pictures are in ${path.relative(root, out)}`)
}
