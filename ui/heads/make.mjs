// Makes the pictures of the heads in `assets/heads`, after a model has changed:
//
//     npm --prefix ui run heads -- "/path/to/a/browser"
//
// The browser is any Chrome, Chromium or Edge. It runs without a window, because only a browser can draw what
// three.js draws. In WSL it can also be the browser of Windows.

import { execFileSync } from 'node:child_process'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { build } from 'vite'

const browser = process.argv[2]
if (!browser) throw new Error('say where a browser is')
const here = import.meta.dirname
const work = join(here, '../node_modules/.heads')
const heads = join(here, '../../assets/heads')
/** A browser of Windows needs the paths of Windows. */
const path = (file) => (browser.startsWith('/mnt/') ? execFileSync('wslpath', ['-w', file], { encoding: 'utf8' }).trim() : file)

rmSync(work, { recursive: true, force: true })
mkdirSync(work, { recursive: true })
try {
  const result = await build({
    configFile: false,
    logLevel: 'error',
    assetsInclude: ['**/*.glb'],
    build: { write: false, target: 'es2023', lib: { entry: join(here, 'heads.ts'), formats: ['es'], fileName: 'heads' } },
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
  if (!drawn.includes('data-ready="yes"')) throw new Error('the browser did not draw the heads')
  mkdirSync(heads, { recursive: true })
  for (const [, who, data] of drawn.matchAll(/<img id="(\w+)" src="data:image\/png;base64,([^"]+)"/g)) {
    writeFileSync(join(heads, `${who}.png`), Buffer.from(data, 'base64'))
    console.log(`assets/heads/${who}.png`)
  }
} finally {
  rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 })
}
