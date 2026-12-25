import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import App from './App.svelte'
import { connect } from './tauri'

vi.mock('./tauri', () => ({ connect: vi.fn() }))

const connection = { address: 'http://127.0.0.1:1234', token: 'secret-token' }
let app: Record<string, unknown>

function open() {
  app = mount(App, { target: document.body })
  flushSync()
}

const shown = () => document.body.textContent!.replace(/\s+/g, ' ')

beforeEach(() => {
  vi.mocked(connect).mockReset()
  vi.stubGlobal('fetch', vi.fn(async () => Response.json({ user_name: null })))
})

afterEach(async () => {
  await unmount(app)
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

test('m2.2 it says that it is starting, and later that the first time takes longer', () => {
  vi.useFakeTimers()
  vi.mocked(connect).mockReturnValue(new Promise(() => {}))
  open()
  expect(shown()).toContain('Starting…')
  expect(shown()).not.toContain('first time')
  vi.advanceTimersByTime(3000)
  flushSync()
  expect(shown()).toContain('The first time takes a little longer.')
})

test('sec-02 it is ready only after the local API has answered, and shows no token', async () => {
  vi.mocked(connect).mockResolvedValue(connection)
  open()
  await vi.waitFor(() => expect(shown()).toContain('Hobha is ready.'))
  expect(fetch).toHaveBeenCalledExactlyOnceWith('http://127.0.0.1:1234/api/settings', {
    headers: { Authorization: 'Bearer secret-token' },
  })
  expect(document.body.innerHTML).not.toContain('secret-token')
})

test('sec-06 a problem is shown as text, and can be tried again', async () => {
  const problem = { message: 'No <b>database</b>.', details: '<img src=x>' }
  vi.mocked(connect).mockRejectedValueOnce(problem).mockResolvedValue(connection)
  open()
  await vi.waitFor(() => expect(shown()).toContain('No <b>database</b>.'))
  expect(document.querySelector('pre')!.textContent).toBe('<img src=x>')
  expect(document.querySelector('img, b')).toBeNull()

  document.querySelector('button')!.click()
  await vi.waitFor(() => expect(shown()).toContain('Hobha is ready.'))
  expect(document.querySelector('[role=alert]')).toBeNull()
})

test('m2.2 it says when the local API does not answer', async () => {
  vi.mocked(connect).mockResolvedValue(connection)
  vi.stubGlobal('fetch', vi.fn(async () => new Response('', { status: 401 })))
  open()
  await vi.waitFor(() => expect(shown()).toContain('The window could not reach Hobha.'))
  expect(shown()).toContain('/api/settings answered 401')
})
