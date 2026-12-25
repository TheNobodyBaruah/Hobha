// The only file that talks to the app window itself. Everything else uses the local API, so that Hobha
// could also run in a browser one day (PRD section 14).

import { invoke } from '@tauri-apps/api/core'
import type { Connection } from './generated/Connection'

/** Waits until Hobha is open. If it cannot open, this throws an `OpenProblem`. */
export function connect(): Promise<Connection> {
  return invoke('connect')
}
