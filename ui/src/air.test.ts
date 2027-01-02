import { expect, test, vi } from 'vitest'
import { Air } from './air.svelte'
import type { Api } from './api'
import type { RecorderView } from './generated/RecorderView'

const view = (id: string | null): RecorderView => ({
  is_possible: true,
  running: id === null ? null : { id, session: 's1', length_ms: 0, records: true, live: null, seconds_left: null, problem: null, holding: null, hidden: [] },
  finishing: 0,
  last: null, stream_broke: null,
})

/** The app, with the truth about the video in `covered`. */
function pretend() {
  let ticket = 0
  const app = {
    covered: true,
    recorder: vi.fn(async () => view('v1')),
    record: vi.fn(async () => view('v1')),
    stopRecording: vi.fn(async () => view(null)),
    cover: vi.fn(async () => {
      app.covered = true
      return { ticket: ++ticket }
    }),
    uncover: vi.fn(async (given: number) => {
      if (given !== ticket) throw new Error('covered since')
      app.covered = false
    }),
  }
  return { app, air: new Air(app as unknown as Api) }
}

test('liv-06 the page never takes an open video for a covered one, although it hears of the recording twice', async () => {
  const { app, air } = pretend()
  let answer!: (view: RecorderView) => void
  app.record.mockReturnValue(new Promise((done) => (answer = done)))
  const began = air.record('s1')
  await air.look() // it hears of the recording before the answer
  await air.uncover(() => true)
  expect([app.covered, air.open]).toEqual([false, true])
  answer(view('v1'))
  await began
  expect(air.open).toBe(true)
  await air.cover()
  expect([app.covered, air.open]).toEqual([true, false])
})

test('liv-06 each recording begins covered', async () => {
  const { app, air } = pretend()
  await air.record('s1')
  await air.uncover(() => true)
  await air.stop()
  app.covered = true
  app.record.mockResolvedValue(view('v2'))
  await air.record('s1')
  expect(air.open).toBe(false)
  await air.uncover(() => true)
  expect([app.covered, air.open]).toEqual([false, true])
})

test('liv-06 the newest wish counts, and what is no longer so is asked again before the video opens', async () => {
  const { app, air } = pretend()
  await air.look()
  const opening = air.uncover(() => true)
  const closing = air.cover()
  await Promise.all([opening, closing])
  expect([app.covered, air.open]).toEqual([true, false])
  await air.uncover(() => false)
  expect(app.uncover).not.toHaveBeenCalled()
})

test('liv-06 when nobody knows whether the video is covered, nothing private is shown, and it asks until it knows', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {})
  const { app, air } = pretend()
  await air.look()
  await air.cover()
  const works = app.cover.getMockImplementation()!
  app.uncover.mockRejectedValueOnce(new Error('lost'))
  app.cover.mockImplementationOnce(works).mockRejectedValueOnce(new Error('lost'))
  await air.uncover(() => true)
  expect([app.covered, air.open]).toEqual([false, true])
  expect(app.uncover).toHaveBeenCalledTimes(2)
})

test('rec-04 an old answer does not bring a stopped recording back', async () => {
  const { app, air } = pretend()
  await air.look()
  let answer!: (view: RecorderView) => void
  app.recorder.mockReturnValueOnce(new Promise((done) => (answer = done)))
  const looks = air.look()
  await air.stop()
  answer(view('v1'))
  await looks
  expect(air.session).toBeNull()
})

/** The holding screen with this number. */
const holding = (number: number, returns = false, to: number | null = null): RecorderView => {
  const now = view('v1')
  return { ...now, running: { ...now.running!, holding: { number, returns }, hidden: [{ from: 4, to }] } }
}

test('liv-07 the holding screen waits for nothing, also not for a cover that hangs', async () => {
  const { app, air } = pretend()
  const hold = vi.fn(async () => ({ recorder: holding(1), ticket: 9 }))
  Object.assign(app, { hold })
  await air.look()
  await air.uncover(() => true)
  app.cover.mockReturnValue(new Promise(() => {}))
  void air.cover()
  await air.hold()
  expect(hold).toHaveBeenCalledTimes(1)
  expect([air.held, air.open]).toEqual([true, false])
})

test('liv-07 an answer that comes too late does not bring an old state back', async () => {
  const { app, air } = pretend()
  let late!: (held: object) => void
  Object.assign(app, {
    hold: vi.fn(() => new Promise((done) => (late = done))),
    comeBack: vi.fn(async () => ({ recorder: holding(1, true, 6), ticket: 3 })),
  })
  app.recorder.mockResolvedValue(holding(1))
  const holds = air.hold()
  await air.look()
  await air.comeBack()
  expect(air.returns).toBe(true)
  late({ recorder: holding(1), ticket: 2 })
  await holds
  expect([air.held, air.returns]).toEqual([false, true])
})

test('liv-07 only a part that has an end is hidden from the user, and only in its own conversation', async () => {
  const { app, air } = pretend()
  app.recorder.mockResolvedValue(holding(1))
  await air.look()
  expect(air.hides('s1', 5)).toBe(false)
  app.recorder.mockResolvedValue(holding(1, true, 6))
  await air.look()
  expect([3, 4, 6, 7].map((seq) => air.hides('s1', seq))).toEqual([false, true, true, false])
  expect(air.hides('s2', 5)).toBe(false)
})

test('liv-07 if the holding screen does not come, the user hears it at once', async () => {
  const { app, air } = pretend()
  Object.assign(app, { hold: vi.fn(async () => Promise.reject(new Error('lost'))) })
  await air.look()
  await air.hold()
  expect(air.problem).toContain('The holding screen did not come, so the video goes on.')
})
