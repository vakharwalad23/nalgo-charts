// What a result was taken on, without anything that names its owner
import { execFileSync, spawn } from 'node:child_process'
import os from 'node:os'

export const machine = () => {
  const mac = process.platform === 'darwin'
  const system = mac
    ? `macOS ${execFileSync('/usr/bin/sw_vers', ['-productVersion'], { encoding: 'utf8' }).trim()}`
    : `${os.type()} ${os.release()}`
  return {
    chip: os.cpus()[0]?.model ?? 'unknown',
    cores: os.cpus().length,
    memory_gb: Math.round(os.totalmem() / 2 ** 30),
    system,
    node: process.versions.node,
  }
}

/** The saved results of this kind of machine. */
export const slug = ({ chip } = machine()) => chip.toLowerCase().replace(/[^a-z0-9]+/g, '-')

const said = (command, args) => execFileSync(command, args, { encoding: 'utf8' })

/** Where the power comes from right now, which decides how fast a laptop runs; null when unknown. */
export const power = () => {
  if (process.platform !== 'darwin') return null
  const battery = said('/usr/bin/pmset', ['-g', 'batt'])
  return {
    source: /drawing from '(.+?)'/.exec(battery)?.[1] ?? 'unknown',
    battery_percent: Number(/(\d+)%/.exec(battery)?.[1] ?? NaN),
    low_power_mode: /lowpowermode\s+1/.test(said('/usr/bin/pmset', ['-g'])),
  }
}

/** The most frames a second the main screen can show; null when unknown. */
export const highestRefresh = () => {
  if (process.platform !== 'darwin') return null
  const script = "ObjC.import('AppKit'); Number($.NSScreen.mainScreen.maximumFramesPerSecond)"
  return Number(said('/usr/bin/osascript', ['-l', 'JavaScript', '-e', script]))
}

/** Keeps the machine and its screen awake until the function it gives is called. */
export const stayAwake = () => {
  if (process.platform !== 'darwin') return () => {}
  const held = spawn('/usr/bin/caffeinate', ['-dimsu', '-w', String(process.pid)], {
    stdio: 'ignore',
  })
  return () => held.kill()
}
