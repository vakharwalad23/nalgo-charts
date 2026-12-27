// Serves a package, this one or the folder in ROOT, to its tests under a strict content security policy
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'

const root = path.resolve(process.env.ROOT ?? path.join(import.meta.dirname, '..'))
const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css',
  '.js': 'text/javascript',
  '.mjs': 'text/javascript',
  '.wasm': 'application/wasm',
}
const POLICY =
  "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'"

http
  .createServer((request, response) => {
    const { pathname } = new URL(request.url ?? '/', 'http://localhost')
    const file = path.join(root, decodeURIComponent(pathname))
    if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
      response.writeHead(404).end()
      return
    }
    response.writeHead(200, {
      'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream',
      'content-security-policy': POLICY,
    })
    fs.createReadStream(file).pipe(response)
  })
  .listen(Number(process.env.PORT ?? 4173), '127.0.0.1')
