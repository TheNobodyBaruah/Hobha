// The files and links of the conversation being set up (CONV-03). Hobha reads them as soon as they are chosen.

import { Refusal, explain, type Api } from './api'
import type { DocumentView } from './generated/DocumentView'

export const MOST_FILES = 20
const MOST_MEGABYTES = 50
/** What the window for choosing files offers. Hobha itself decides what it can read. */
export const KINDS = '.pdf,.docx,.html,.htm,.md,.markdown,.txt,.text'

export interface ChosenFile {
  /** Only tells the rows on the screen apart. */
  row: number
  name: string
  /** `null` while Hobha reads it, or if that did not work. */
  document: DocumentView | null
  /** Why it cannot be used. */
  problem: string
  stop: AbortController
}

let rows = 0

export const usable = (files: ChosenFile[]) => files.filter((file) => !file.problem)
export const reading = (files: ChosenFile[]) => files.some((file) => !file.document && !file.problem)
export const ids = (files: ChosenFile[]) => usable(files).flatMap((file) => file.document?.id ?? [])

/** Sends the files one after another. `files` changes while that goes on. */
export async function addFiles(api: Api, files: ChosenFile[], chosen: File[]) {
  const waiting = chosen.map((content) => {
    const large = content.size > MOST_MEGABYTES * 1024 * 1024
    const file = show(files, content.name, large ? `This file is larger than ${MOST_MEGABYTES} MB.` : '')
    return { content, file }
  })
  for (const { content, file } of waiting) await take(files, file, (signal) => api.addDocument(content, signal))
}

/** Reads a web page once, now. After that it is treated like a file. */
export async function addLink(api: Api, files: ChosenFile[], address: string) {
  await take(files, show(files, address, ''), (signal) => api.addLink(address, signal))
}

function show(files: ChosenFile[], name: string, wrong: string): ChosenFile {
  const full = usable(files).length >= MOST_FILES
  const problem = wrong || (full ? `A conversation can have at most ${MOST_FILES} files.` : '')
  files.push({ row: ++rows, name, document: null, problem, stop: new AbortController() })
  return files.at(-1)! // from the list, so that the screen sees its changes
}

async function take(files: ChosenFile[], file: ChosenFile, read: (signal: AbortSignal) => Promise<DocumentView>) {
  if (file.problem || file.stop.signal.aborted) return
  try {
    const document = await read(file.stop.signal)
    if (ids(files).includes(document.id)) file.problem = 'This file is in the list already.'
    else file.document = document
  } catch (error) {
    file.problem = explain(error)
  }
}

export async function removeFile(api: Api, files: ChosenFile[], file: ChosenFile) {
  file.stop.abort()
  files.splice(
    files.findIndex((other) => other.row === file.row),
    1,
  )
  // If this fails, Hobha forgets it at the next start.
  if (file.document) await api.dropDocument(file.document.id).catch(() => {})
}

/** Asks how far the search model is, and whether the files are still there. */
export async function lookAgain(api: Api, files: ChosenFile[]) {
  for (const file of usable(files)) {
    if (!file.document) continue
    try {
      const { read } = await api.document(file.document.id)
      file.document.read = read
    } catch (error) {
      // It went away together with a conversation that was deleted.
      if (error instanceof Refusal && error.reason === 'not_found') {
        file.document = null
        file.problem = 'Hobha has forgotten this file. Remove it here, and add it again.'
      }
    }
  }
}
