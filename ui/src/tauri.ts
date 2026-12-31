// The only file that talks to the app window itself. Everything else uses the local API, so that Hobha
// could also run in a browser one day (PRD section 14).

import { invoke } from '@tauri-apps/api/core'
import type { Connection } from './generated/Connection'

/**
 * Asks where to save a conversation, and saves it there (HIST-07). Gives the name of the file, or nothing
 * if the user changed their mind.
 */
export function exportConversation(id: string): Promise<string | null> {
  return invoke('export_conversation', { id })
}

/** Shows the folder with the files that the agents of a conversation wrote (TOOL-05). */
export function openFolder(id: string): Promise<void> {
  return invoke('open_folder', { id })
}

/** Plays a video in the program that the user has for that (REC-03). */
export function openVideo(id: string): Promise<void> {
  return invoke('open_video', { id })
}

/** Shows a video in its folder. */
export function showVideo(id: string): Promise<void> {
  return invoke('show_video', { id })
}

/** Where new videos go. */
export function videosFolder(): Promise<string> {
  return invoke('videos_folder')
}

/** Asks the user for another folder (REC-02). Gives it, or nothing if the user changed their mind. */
export function chooseVideosFolder(): Promise<string | null> {
  return invoke('choose_videos_folder')
}

/** Waits until Hobha is open. If it cannot open, this throws an `OpenProblem`. */
export function connect(): Promise<Connection> {
  return invoke('connect')
}
