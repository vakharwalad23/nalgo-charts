// What a result was taken on, without anything that names its owner
import { execFileSync } from 'node:child_process'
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
