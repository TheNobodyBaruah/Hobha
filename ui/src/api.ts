// The local API (PRD section 10).

import type { AppChoices } from './generated/AppChoices'
import type { Connection } from './generated/Connection'

export class Api {
  readonly #connection: Connection

  constructor(connection: Connection) {
    this.#connection = connection
  }

  settings(): Promise<AppChoices> {
    return this.#get('/api/settings')
  }

  async #get<T>(path: string): Promise<T> {
    const { address, token } = this.#connection
    const response = await fetch(address + path, { headers: { Authorization: `Bearer ${token}` } })
    if (!response.ok) throw new Error(`${path} answered ${response.status}`)
    return response.json()
  }
}
