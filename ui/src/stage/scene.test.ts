import { Box3, type BufferGeometry, Color, Group, Mesh, type MeshToonMaterial, type Object3D, Texture, Vector3 } from 'three'
import { expect, test, vi } from 'vitest'
import { AVATARS } from '../draft'
import { bitAt, BOLTS, blaster } from './bolts'
import { CAST, type Who } from './cast'
import { Creature } from './creature'
import { aimAt, arc, BEATS, lookedAt, nobody, type Role, SCENE, sceneAt, shooterAt, type Shot, targetAt } from './scene'
import { seats, USER_PLACE } from './seats'
import { STOOL } from './shapes'
import { Shooting } from './shooting'
import { ROOM } from './view'

const END = SCENE / 1000
const times = Array.from({ length: 401 }, (_, i) => (i / 400) * END)
const shot: Shot = { shooter: 'sam', target: 'tom', reason: '', at: 1000, since: 5000, goes: true }
const make = (who: Who, place = { x: 0, z: -1 }) => new Creature(who, place, 0, { draw: () => new Texture() })
const still = { time: 0, mood: 'idle', talking: false, moves: true, blinks: false } as const
/** Without the kick of the blaster, which is sudden on purpose. */
const numbers = ({ kick: _, ...role }: Role) => Object.values(role).filter((value) => typeof value === 'number')

test('elm-07 the scene lasts four seconds, and stands still in a replay that is paused', () => {
  expect(SCENE).toBe(4000)
  expect(sceneAt(shot, 5000)).toBe(1000)
  expect(sceneAt(shot, 6500)).toBe(2500)
  expect(sceneAt(shot, 60_000)).toBe(SCENE)
  expect(sceneAt({ ...shot, goes: false }, 60_000)).toBe(1000)
})

test('elm-07 the shooter fires, sits down and only listens, and the target is hit, dizzy and gone', () => {
  const after = (moods: string[]) => moods.filter((mood, i) => mood !== moods[i - 1])
  expect(after(times.map((time) => shooterAt(time).mood))).toEqual(['firing', 'silenced'])
  expect(after(times.map((time) => targetAt(time).mood))).toEqual(['listening', 'hit', 'eliminated'])
  expect(shooterAt(BEATS.fires)).toMatchObject({ stands: 1, turned: 1, blaster: 1 })
  expect(targetAt(BEATS.gone + 0.2).size).toBe(0)
  expect(lookedAt(shot, 1)).toBe('sam')
  expect(lookedAt(shot, 2)).toBe('tom')
})

test('elm-07 nobody jumps when the scene begins, goes on, or is over', () => {
  for (const [role, before, after] of [
    [shooterAt, nobody('idle'), nobody('silenced')],
    [targetAt, nobody('listening'), nobody('eliminated')],
  ] as const) {
    numbers(role(0)).forEach((value, i) => expect(value).toBeCloseTo(numbers(before)[i]!))
    numbers(role(END)).forEach((value, i) => expect(value).toBeCloseTo(numbers(after)[i]!))
    for (const [i, time] of times.entries()) {
      if (!i) continue
      const last = numbers(role(times[i - 1]!))
      numbers(role(time)).forEach((value, n) => expect(Math.abs(value - last[n]!), `${time}`).toBeLessThan(0.15))
    }
  }
})

test('elm-07 only the target flashes, softly, and once in a scene', () => {
  const flash = times.map((time) => targetAt(time).flash)
  const brighter = flash.map((value, i) => value > (flash[i - 1] ?? 0))
  expect(brighter.filter((one, i) => one && !brighter[i - 1])).toHaveLength(1) // it gets brighter once
  expect(times.every((time) => shooterAt(time).flash === 0)).toBe(true)
  // Half as bright as it could be, and it takes more than a tenth of a second to get there.
  const one = make('frostpip')
  one.live(still, 0, 1, { ...nobody('hit'), flash: 1 })
  one.group.traverse((part) => {
    const light = part instanceof Mesh && (part.material as MeshToonMaterial).emissive
    if (light) expect(light.r).toBeLessThan(0.6)
  })
  expect(times[flash.indexOf(Math.max(...flash))]! - BEATS.hits).toBeGreaterThan(0.1)
})

test('elm-07 every creature has its own bolt, which begins in the blaster, hits, and is gone in time', () => {
  expect(new Set(Object.keys(BOLTS))).toEqual(new Set(AVATARS))
  const looks = AVATARS.map((who) => {
    const bolt = BOLTS[who]
    for (let i = 0; i < bolt.count; i++) {
      const seen = times.flatMap((time) => bitAt(bolt, i, time) ?? [])
      expect(seen[0]!.along, who).toBeLessThan(0.05)
      expect(Math.hypot(seen[0]!.aside, seen[0]!.up), who).toBeLessThan(0.1)
      expect(seen.some(({ along }) => along === 1), who).toBe(true)
      for (const { aside, up, out, size } of seen) {
        expect(Math.hypot(aside, up), who).toBeLessThan(0.8)
        expect(Math.hypot(...out), who).toBeLessThan(2)
        expect(size, who).toBeLessThan(0.4)
      }
      expect(bitAt(bolt, i, BEATS.fires - 0.01)).toBeNull()
      expect(bitAt(bolt, i, BEATS.gone), who).toBeNull()
    }
    const colours = new Set<string>()
    for (const { geometry } of bolt.bits()) {
      const paint = geometry.getAttribute('color')
      for (let i = 0; i < paint.count; i++) colours.add(new Color(paint.getX(i), paint.getY(i), paint.getZ(i)).getHexString())
    }
    return JSON.stringify([[...colours].sort(), [0.1, 0.2, 0.3].map((time) => bolt.way(2, time)), bolt.burst])
  })
  expect(new Set(looks).size).toBe(10)
})

test('elm-07 the blaster has the colours of its owner', () => {
  for (const who of AVATARS) {
    const colours = new Set<string>()
    blaster(who).traverse((one) => {
      if (!(one instanceof Mesh)) return
      const paint = (one.geometry as BufferGeometry).getAttribute('color')
      for (let i = 0; i < paint.count; i++) colours.add(new Color(paint.getX(i), paint.getY(i), paint.getZ(i)).getHexString())
    })
    const { main, soft, accent } = CAST[who]
    expect(colours, who).toEqual(new Set([main, soft, accent].map((colour) => new Color(colour).getHexString())))
  }
})

test('elm-07 the bolt flies over everyone who sits in between, at any table', () => {
  const highest = Math.max(...AVATARS.map((who) => make(who).height))
  const wide = 0.5 // from the middle of a head to where the bolt no longer touches it
  let met = 0
  for (let count = 2; count <= 10; count++) {
    const places = seats(count)
    for (const from of places) {
      for (const to of places) {
        if (from === to) continue
        const others = [USER_PLACE, ...places].filter((one) => one !== from && one !== to)
        const [start, end] = [{ ...from, y: 1.55 }, { ...to, y: 0.95 }]
        const high = arc(start, end, others)
        for (let along = 0; along <= 1; along += 0.02) {
          const [x, z] = [from.x + (to.x - from.x) * along, from.z + (to.z - from.z) * along]
          const y = start.y + (end.y - start.y) * along + high * 4 * along * (1 - along)
          expect(y).toBeLessThan(ROOM.height - 2)
          for (const other of others) {
            const where = `${count} seats, ${places.indexOf(from)} to ${places.indexOf(to)}, over ${places.indexOf(other)}`
            if (Math.hypot(x - other.x, z - other.z) > wide) continue
            expect(y, where).toBeGreaterThan(highest + 0.1)
            met++
          }
        }
      }
    }
  }
  expect(met).toBeGreaterThan(0)
})

const lowest = (of: Object3D) => new Box3().setFromObject(of, true).min.y

test('elm-07 the shooter stands on its stool, turned to the target, and its name goes up with it', () => {
  for (const who of AVATARS) {
    const one = make(who)
    one.live(still, 0, 1, { ...nobody('firing'), stands: 1, turned: 1 }, { turn: 0.8, back: 0 })
    one.group.updateMatrixWorld(true)
    expect(lowest(one.group), who).toBeGreaterThan(STOOL - 0.06)
    expect(lowest(one.group), who).toBeLessThan(STOOL + 0.12)
    expect(one.group.rotation.y).toBeCloseTo(0.8)
    expect(one.top).toBeGreaterThan(one.height + 0.3)
    one.live(still, 0, 1)
    expect([one.top, one.group.rotation.y]).toEqual([one.height, 0])
  }
})

test('elm-07 only the shooter is dimmed, and the seat of the target is empty', () => {
  const [one, other] = [make('starlet'), make('starlet')]
  const light = (of: Creature) => {
    const all: number[] = []
    of.group.traverse((part) => part instanceof Mesh && 'emissive' in part.material && all.push(part.material.color.r))
    return Math.max(...all)
  }
  one.live(still, 0, 1, nobody('silenced'))
  expect(light(one)).toBeLessThan(0.7)
  expect(light(other)).toBe(1)
  other.live(still, 0, 1, nobody('eliminated'))
  expect(other.group.visible).toBe(false)
  expect(other.top).toBeLessThan(1) // its name stands over the empty stool
  other.live(still, 0, 1)
  expect(other.group.visible).toBe(true) // a replay can go back
})

test('stg-07 elm-07 what flies needs little work, and nothing of it stays', () => {
  for (const avatar of AVATARS) {
    const [place, target] = [{ x: 0, z: -2.4 }, { x: 0, z: 2.4 }]
    const creature = make(avatar, place)
    const what = new Shooting({ avatar, creature, place }, target, [])
    let most = 0
    for (const time of times) {
      what.show(time)
      let triangles = 0
      const count = (one: Object3D) => {
        if (one instanceof Mesh) triangles += (one.geometry.index ?? one.geometry.getAttribute('position')).count / 3
      }
      what.group.traverseVisible(count)
      creature.hand.traverseVisible(count)
      most = Math.max(most, triangles)
    }
    expect(most, avatar).toBeGreaterThan(1000)
    expect(most, avatar).toBeLessThan(25_000)
    const freed = vi.fn()
    const shapes = new Set<BufferGeometry>()
    for (const group of [what.group, creature.hand] as Group[]) group.traverse((one) => one instanceof Mesh && shapes.add(one.geometry))
    for (const shape of shapes) shape.addEventListener('dispose', freed)
    what.dispose()
    expect(freed, avatar).toHaveBeenCalledTimes(shapes.size)
    expect(creature.hand.children).toHaveLength(0)
  }
})

test('elm-07 the bolt leaves the blaster where that ends, for every creature', () => {
  for (const avatar of AVATARS) {
    const [place, target] = [{ x: 1, z: -2.2 }, { x: -2, z: 2 }]
    const creature = make(avatar, place)
    const what = new Shooting({ avatar, creature, place }, target, [])
    const aim = aimAt(place, target)
    const time = BEATS.fires + 0.001
    what.show(time)
    for (let i = 0; i < 10; i++) creature.live({ ...still, time, mood: 'firing' }, 0, 1, shooterAt(time), aim)
    creature.group.updateMatrixWorld(true)
    const box = new Box3().setFromObject(creature.hand, true)
    const first = what.group.children[0]!.getWorldPosition(new Vector3())
    expect(box.distanceToPoint(first), avatar).toBeLessThan(0.15)
  }
})

test('elm-07 the blaster never touches the target, also if that is the next one at a full table', () => {
  const places = seats(10)
  for (const [i, target] of places.entries()) {
    for (const place of [places[i - 1], places[i + 1]]) {
      if (!place) continue
      const avatar = AVATARS[i]!
      const creature = make(avatar, place)
      new Shooting({ avatar, creature, place }, target, []).show(1.1)
      for (let n = 0; n < 10; n++) creature.live({ ...still, time: 1.1, mood: 'firing' }, 0, 1, shooterAt(1.1), aimAt(place, target))
      creature.group.updateMatrixWorld(true)
      const { min, max } = new Box3().setFromObject(creature.hand, true)
      const near = new Vector3(Math.min(max.x, Math.max(min.x, target.x)), 0, Math.min(max.z, Math.max(min.z, target.z)))
      expect(near.distanceTo(new Vector3(target.x, 0, target.z))).toBeGreaterThan(0.6)
    }
  }
})
