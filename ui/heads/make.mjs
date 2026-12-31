// Makes the pictures of the heads in `assets/heads`, after a model has changed. `browser.mjs` says which browser it needs:
//
//     npm --prefix ui run heads -- "/path/to/a/browser"

import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pictures } from './browser.mjs'

const heads = join(import.meta.dirname, '../../assets/heads')
mkdirSync(heads, { recursive: true })
for (const [who, picture] of await pictures(process.argv[2], join(import.meta.dirname, 'heads.ts'))) {
  writeFileSync(join(heads, `${who}.png`), picture)
  console.log(`assets/heads/${who}.png`)
}
