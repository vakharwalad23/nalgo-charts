// Serves dist/bench packed with Brotli, with the headers that give a page its fine clock
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css',
  '.js': 'text/javascript',
  '.json': 'application/json',
  '.wasm': 'application/wasm',
}

// Safari and Node refuse some ports, such as 4190
export const PORT = 4177

export const serve = (port = 0) => {
  const root = path.join(import.meta.dirname, '../../dist/bench')
  const server = http.createServer((request, response) => {
    const { pathname } = new URL(request.url ?? '/', 'http://localhost')
    const file = path.join(root, decodeURIComponent(pathname === '/' ? '/index.html' : pathname))
    if (!file.startsWith(root + path.sep) || !fs.existsSync(file)) {
      response.writeHead(404).end()
      return
    }
    const packed = fs.existsSync(`${file}.br`)
    const body = fs.readFileSync(packed ? `${file}.br` : file)
    response.writeHead(200, {
      'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream',
      'content-length': body.length,
      ...(packed ? { 'content-encoding': 'br' } : {}),
      'cache-control': 'no-store',
      'cross-origin-opener-policy': 'same-origin',
      'cross-origin-embedder-policy': 'require-corp',
    })
    response.end(body)
  })
  return new Promise((done) => {
    server.listen(port, '127.0.0.1', () => done({ server, port: server.address().port }))
  })
}

if (process.argv[1] === import.meta.filename) {
  const { port } = await serve(Number(process.env.PORT ?? PORT))
  console.log(`http://127.0.0.1:${port}`)
}
