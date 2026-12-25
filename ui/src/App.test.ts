import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import App from './App.svelte'
import type { ProviderView } from './generated/ProviderView'
import type { Update } from './generated/Update'
import { connect } from './tauri'

vi.mock('./tauri', () => ({ connect: vi.fn() }))

const connection = { address: 'http://127.0.0.1:1234', token: 'secret-token' }
const nvidia: ProviderView = { id: 'p1', kind: 'nvidia', label: 'NVIDIA', address: 'https://integrate.api.nvidia.com/v1', has_key: true }
let app: Record<string, unknown>

/** What the local API answers, such as `GET /api/settings`. A test can change it. */
let answers: Record<string, (body: any) => unknown>
let asked: { what: string; body: any; headers: Record<string, string> }[]

const session = (more = {}) => ({
  id: 's1', kind: 'conversation', topic: 'Tea?', terms: '', user_name: null, status: 'running', end_reason: null,
  settings: {}, agents: [{ id: 'a1', name: 'Sam' }], created_at: '', last_seq: 1, ...more,
})
const refuse = (reason: string, message: string) => Response.json({ reason, message, agent: null }, { status: 409 })

function events(...updates: unknown[]): Response {
  const text = updates.map((update) => `id: 1\ndata: ${JSON.stringify(update)}\n\n`).join('')
  return new Response(text)
}
const event = (seq: number, kind: string, payload: unknown) =>
  ({ type: 'event', event: { session: 's1', seq, at: '', kind, payload } }) as unknown as Update

beforeEach(() => {
  asked = []
  answers = {
    'GET /api/settings': () => ({ user_name: null }),
    'GET /api/providers': () => [nvidia],
    'GET /api/agents': () => [],
    'GET /api/sessions?state=running': () => [],
    'GET /api/sessions?state=ending': () => [],
    'GET /api/sessions?state=paused': () => [],
  }
  vi.mocked(connect).mockReset().mockResolvedValue(connection)
  vi.stubGlobal('fetch', async (address: string, { method, body, headers }: any) => {
    const what = `${method} ${address.replace(connection.address, '')}`
    asked.push({ what, body: body && JSON.parse(body), headers })
    const answer = answers[what]?.(asked.at(-1)!.body)
    if (answer instanceof Response) return answer
    return answer === undefined ? new Response(null, { status: 204 }) : Response.json(answer)
  })
})

afterEach(async () => {
  await unmount(app)
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

function open() {
  app = mount(App, { target: document.body })
  flushSync()
}

const shown = () => document.body.textContent!.replace(/\s+/g, ' ')
const see = (text: string) => vi.waitFor(() => expect(shown()).toContain(text))
const times = (what: string) => asked.filter((one) => one.what === what).length

function press(name: string) {
  const buttons = [...document.querySelectorAll('button')]
  const button = buttons.find((one) => (one.ariaLabel ?? one.getAttribute('aria-label') ?? one.textContent!.trim()) === name)
  if (!button) throw new Error(`no button "${name}"`)
  button.click()
  flushSync()
}

/** Types into every field with this label. */
function type(label: string, text: string) {
  const labels = [...document.querySelectorAll('label')].filter((one) => one.textContent!.trim().startsWith(label))
  expect(labels.length).toBeGreaterThan(0)
  for (const [n, one] of labels.entries()) {
    const field = one.querySelector('input, textarea') as HTMLInputElement
    field.value = text.replace('#', String(n + 1))
    field.dispatchEvent(new Event('input', { bubbles: true }))
  }
  flushSync()
}

async function fillIn() {
  open()
  await see('New conversation')
  await see('is sent to NVIDIA')
  type('Topic', 'Tea?')
  type('Name', 'Agent #')
  type('Model', 'some/model')
}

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

test('sec-02 every request has the token, and the page never shows it', async () => {
  open()
  await see('NVIDIA')
  expect(asked.length).toBeGreaterThan(2)
  for (const { headers } of asked) expect(headers.Authorization).toBe('Bearer secret-token')
  expect(document.body.innerHTML).not.toContain('secret-token')
})

test('sec-06 a problem is shown as text, and can be tried again', async () => {
  const problem = { message: 'No <b>database</b>.', details: '<img src=x>' }
  vi.mocked(connect).mockRejectedValueOnce(problem)
  open()
  await see('No <b>database</b>.')
  expect(document.querySelector('pre')!.textContent).toBe('<img src=x>')
  expect(document.querySelector('img, b')).toBeNull()

  press('Try again')
  await see('Who speaks next')
  expect(document.querySelector('[role=alert]')).toBeNull()
})

test('m2.2 it says when the local API does not answer', async () => {
  answers['GET /api/sessions?state=running'] = () => new Response('', { status: 401 })
  open()
  await see('The window could not reach Hobha.')
  expect(shown()).toContain('/api/sessions?state=running answered 401')
})

test('sec-01 a key is sent once and then gone from the page', async () => {
  let providers: ProviderView[] = []
  answers['GET /api/providers'] = () => providers
  answers['POST /api/providers'] = () => (providers = [nvidia])[0]
  open()
  await see('Your agents need a provider')
  press('Open Settings')
  press('Add NVIDIA')
  type('Key', 'test-SECRET')
  const field = document.querySelector<HTMLInputElement>('input[type=password]')!
  expect(field.value).toBe('test-SECRET')
  press('Save provider')
  await see('Key saved')
  expect(asked.find((one) => one.what === 'POST /api/providers')!.body).toEqual({
    kind: 'nvidia', label: 'NVIDIA', address: null, key: 'test-SECRET',
  })
  expect(document.querySelector('input[type=password]')).toBeNull()

  press('Change NVIDIA')
  expect(document.querySelector<HTMLInputElement>('input[type=password]')!.value).toBe('')
  press('Save provider')
  await vi.waitFor(() => expect(times('PATCH /api/providers/p1')).toBe(1))
  expect(asked.find((one) => one.what.startsWith('PATCH'))!.body.key).toBeNull()
})

test('sec-01 a new provider whose key could not be kept is not added twice', async () => {
  let providers: ProviderView[] = []
  answers['GET /api/providers'] = () => providers
  answers['POST /api/providers'] = () => {
    providers = [{ ...nvidia, has_key: false }]
    return refuse('keychain', "Hobha could not use this computer's keychain: it is locked.")
  }
  open()
  await see('Your agents need a provider')
  press('Open Settings')
  press('Add NVIDIA')
  type('Key', 'test-SECRET')
  press('Save provider')
  await see('it is locked')
  await see('No key')
  expect(document.querySelector('input[type=password]')).toBeNull()
})

test('u1 a conversation is set up, started, watched and stopped', async () => {
  answers['POST /api/sessions'] = () => session({ status: 'draft' })
  answers['POST /api/sessions/s1/start'] = () => refuse('no_provider', 'Look at its provider and key in Settings')
  await fillIn()
  press('Start')
  await see('Look at its provider and key in Settings')
  expect(asked.find((one) => one.what === 'POST /api/sessions')!.body).toMatchObject({
    topic: 'Tea?', agents: [{ name: 'Agent 1', provider: 'p1', avatar: 'emberling' }, { name: 'Agent 2', avatar: 'dewdrop' }],
  })

  // The draft that was saved is used again, also after a look at another screen.
  press('Settings')
  press('New conversation')
  await see('is sent to NVIDIA')
  delete answers['POST /api/sessions/s1/start']
  answers['GET /api/sessions/s1'] = () => session()
  answers['GET /api/sessions/s1/events?after=0'] = () =>
    events(
      event(2, 'MessageCommitted', { author: { agent: 'a1' }, text: '<img src=x> Tea!', to: null, cut_off: false }),
      event(3, 'TurnCancelled', { agent: 'a1', turn: 3, reason: { failed: 'the key was refused' } }),
    )
  press('Start')
  await see('Sam: <img src=x> Tea!')
  await see('Sam could not answer: the key was refused')
  expect(document.querySelector('img')).toBeNull() // SEC-06
  expect(times('POST /api/sessions')).toBe(1)

  answers['GET /api/sessions/s1'] = () => session({ status: 'ended' })
  press('Stop')
  await vi.waitFor(() => expect(times('POST /api/sessions/s1/stop')).toBe(1))
  // After the connection was lost, it goes on after the last event it has seen.
  await vi.waitFor(() => expect(times('GET /api/sessions/s1/events?after=3')).toBe(1), 3000)
  await see('Ended')
})

test('u5 a page that loads again finds the running conversation and its Stop button', async () => {
  answers['GET /api/sessions?state=running'] = () => [session()]
  answers['GET /api/sessions/s1'] = () => session()
  answers['GET /api/sessions/s1/events?after=0'] = () => events()
  open()
  await see('Tea?')
  press('Stop')
  await vi.waitFor(() => expect(times('POST /api/sessions/s1/stop')).toBe(1))
})

test('prd-5.1 a conversation that was paused by closing Hobha can be continued', async () => {
  const paused = session({ id: 's2', status: 'paused' })
  answers['GET /api/sessions?state=paused'] = () => [session({ status: 'paused' }), paused] // oldest first
  answers['GET /api/sessions/s2'] = () => paused
  answers['GET /api/sessions/s2/events?after=0'] = () => events()
  open()
  await see('Who speaks next') // it does not push itself to the front
  press('Conversation')
  await see('Paused')
  press('Continue')
  await vi.waitFor(() => expect(times('POST /api/sessions/s2/resume')).toBe(1))
})

test('agt-01 agents are saved for later and added again', async () => {
  const sam = { id: 'x', name: 'Sam', avatar: 'dewdrop', system_prompt: 'Tea.', provider: null, model: 'm' }
  answers['GET /api/agents'] = () => [sam]
  open()
  await see('Add a saved agent…')
  const select = [...document.querySelectorAll('select')].at(-1)!
  select.value = 'x'
  select.dispatchEvent(new Event('change', { bubbles: true }))
  flushSync()
  expect(shown()).toContain('Agents (2 of 10)') // it took the first empty place
  const names = [...document.querySelectorAll('.field input[maxlength]')].map((one) => (one as HTMLInputElement).value)
  expect(names).toEqual(['Sam', ''])
  // The second card had this avatar already, and keeps it.
  const chosen = [...document.querySelectorAll<HTMLInputElement>('input[type=radio]:checked')].slice(0, 2)
  expect(chosen.map((one) => one.value)).toEqual(['emberling', 'dewdrop'])
})

test('agt-05 the user can read what each agent is told', async () => {
  answers['POST /api/prompt-preview'] = () => [{ agent: 'Agent 1', prompt: 'You are <b>Agent 1</b>.' }]
  await fillIn()
  press('Show what each agent is told')
  await see('You are <b>Agent 1</b>.')
})

test('sec-08 the page says who receives the conversation, and that NVIDIA logs it', async () => {
  const ollama = { ...nvidia, id: 'p2', kind: 'openai_compatible', label: 'Ollama', address: 'http://localhost:11434/v1' }
  // Added with "Add another service" instead of "Add NVIDIA", which changes nothing about who gets it.
  const other = { ...ollama, id: 'p3', label: 'Mine', address: 'https://integrate.api.nvidia.com/v1' }
  answers['GET /api/providers'] = () => [ollama, nvidia, other]
  open()
  await see('is sent to Ollama.')
  expect(shown()).not.toContain("NVIDIA's free trial")
  const select = document.querySelector('select')!
  select.selectedIndex = 2
  select.dispatchEvent(new Event('change', { bubbles: true }))
  flushSync()
  expect(shown()).toContain("is sent to Ollama, NVIDIA. NVIDIA's free trial logs what it receives")
  select.selectedIndex = 3
  select.dispatchEvent(new Event('change', { bubbles: true }))
  flushSync()
  expect(shown()).toContain("is sent to Ollama, Mine. NVIDIA's free trial")
})
