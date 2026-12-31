// Makes the holding screen of a recording, `assets/pictures/holding.png` (LIV-07). `../heads/browser.mjs` says which browser it
// needs:
//
//     npm --prefix ui run holding -- "/path/to/a/browser"

import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pictures } from '../heads/browser.mjs'

const [[, picture]] = await pictures(process.argv[2], join(import.meta.dirname, 'holding.ts'))
writeFileSync(join(import.meta.dirname, '../../assets/pictures/holding.png'), picture)
console.log(`assets/pictures/holding.png, ${picture.length} bytes`)
