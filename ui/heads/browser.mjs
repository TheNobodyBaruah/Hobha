// Runs a page of the stage in a browser without a window, because only a browser can draw what three.js draws. The browser is
// any Chrome, Chromium or Edge. In WSL it can also be the browser of Windows.

import { execFileSync } from 'node:child_process'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { build } from 'vite'

const work = join(import.meta.dirname, '../node_modules/.drawn')

/** The PNG pictures that this page has made, by the `id` of their `<img>`. The page sets `data-ready` when it is done. */
export async function pictures(browser, entry) {
  if (!browser) throw new Error('say where a browser is')
  /** A browser of Windows needs the paths of Windows. */
  const path = (file) => (browser.startsWith('/mnt/') ? execFileSync('wslpath', ['-w', file], { encoding: 'utf8' }).trim() : file)
  rmSync(work, { recursive: true, force: true })
  mkdirSync(work, { recursive: true })
  try {
    const result = await build({
      configFile: false,
      logLevel: 'error',
      assetsInclude: ['**/*.glb'],
      build: { write: false, target: 'es2023', lib: { entry, formats: ['es'], fileName: 'drawn' } },
    })
    const { code } = [result].flat()[0].output[0]
    const page = join(work, 'index.html')
    writeFileSync(page, `<!doctype html><body><script type="module">${code.replaceAll('</script', '<\\/script')}</script>`)
    const options = ['--headless=new', '--no-first-run', '--disable-extensions', '--virtual-time-budget=20000', '--dump-dom']
    const drawn = execFileSync(browser, [...options, `--user-data-dir=${path(work)}`, path(page)], {
      encoding: 'utf8',
      maxBuffer: 1e8,
      timeout: 60_000,
      stdio: ['ignore', 'pipe', 'ignore'],
    })
    if (!drawn.includes('data-ready="yes"')) throw new Error('the browser did not draw it')
    const found = drawn.matchAll(/<img id="(\w+)" src="data:image\/png;base64,([^"]+)"/g)
    return [...found].map(([, name, data]) => [name, Buffer.from(data, 'base64')])
  } finally {
    rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 })
  }
}
