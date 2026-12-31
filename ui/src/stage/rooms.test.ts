import { Box3, BufferGeometry, Color, Group, Mesh, MeshBasicMaterial, Texture, Vector3 } from 'three'
import { expect, test, vi } from 'vitest'
import type { RoomTheme } from '../generated/RoomTheme'
import { CAST, type Who } from './cast'
import { Furniture, inTheWay } from './furniture'
import { loadSketch, sketch } from './pictures'
import { seats, USER_PLACE } from './seats'
import { SIMPLE, THEMES } from './theme'
import { between, closeUp, facing, isInside, MARGIN, nearerTo, ROOM, wholeTable } from './view'

const NAMES = Object.keys(THEMES) as RoomTheme[]
const FURNISHED = NAMES.filter((name) => name !== 'simple')
const furnish = (name: RoomTheme) => {
  const room = new Furniture()
  THEMES[name].furnish?.(room)
  return room.finish()
}
const rooms = Object.fromEntries(NAMES.map((name) => [name, furnish(name)])) as Record<RoomTheme, Furniture>
const boxOf = (group: Group) => new Box3().setFromObject(group, true)

test('stg-10 the simple room is as before, and the others have things in them', () => {
  expect(THEMES.simple).toBe(SIMPLE)
  expect(rooms.simple.group.children).toHaveLength(0)
  for (const name of FURNISHED) expect(rooms[name].pieces.length, name).toBeGreaterThan(5)
})

test('stg-07 stg-10 no room needs more than 40,000 triangles, or many pieces of work for the graphics card', () => {
  for (const name of NAMES) {
    let [triangles, meshes] = [0, 0]
    rooms[name].group.traverse((one) => {
      if (!(one instanceof Mesh)) return
      meshes++
      triangles += (one.geometry as BufferGeometry).getAttribute('position').count / 3
    })
    expect(triangles, name).toBeLessThan(40_000)
    expect(meshes, name).toBeLessThan(45)
  }
})

test('stg-02 stg-10 what is fixed never gets in the way of the camera, and everything is inside the room', () => {
  const [wide, deep] = [ROOM.width / 2, ROOM.depth / 2]
  for (const name of FURNISHED) {
    const { group, pieces } = rooms[name]
    for (const one of group.children as Group[]) {
      const { min, max } = boxOf(one)
      const where = `${name} ${min.toArray().map(Math.round)} ${max.toArray().map(Math.round)}`
      const almost = 0.01
      expect(min.x, where).toBeGreaterThan(-wide - almost)
      expect(max.x, where).toBeLessThan(wide + almost)
      expect(min.z, where).toBeGreaterThan(-deep - almost)
      expect(max.z, where).toBeLessThan(deep + almost)
      expect(max.y, where).toBeLessThan(ROOM.height)
      if (pieces.includes(one)) {
        // Nobody who sits at the table touches it, with wings and tails.
        const free = min.x > 5.5 || max.x < -5.5 || min.z > 3.7 || max.z < -3.7
        expect(free, where).toBe(true)
        continue
      }
      const flat = max.y < 0.06
      const onTable = min.y > 0.8 && max.y < 1.4 && Math.max(-min.x, max.x, -min.z, max.z) < 0.6
      const alongWall = min.x > wide - MARGIN || max.x < -wide + MARGIN || min.z > deep - MARGIN || max.z < -deep + MARGIN
      expect(flat || onTable || alongWall, where).toBe(true)
    }
  }
})

test('stg-10 a thing is hidden when the camera is in it, or when it stands before someone', () => {
  const box = new Box3(new Vector3(7, 0, -1), new Vector3(9, 2, 1))
  expect(inTheWay(box, new Vector3(8, 1, 0)), 'inside').toBe(true)
  expect(inTheWay(box, new Vector3(9.2, 1, 0)), 'almost inside').toBe(true)
  expect(inTheWay(box, new Vector3(12, 1.2, 0)), 'behind it').toBe(true)
  expect(inTheWay(box, new Vector3(-9, 2, 0)), 'on the other side of the table').toBe(false)
  expect(inTheWay(box, new Vector3(8, 9, 0)), 'high above it').toBe(false)
})

test('stg-09 stg-10 the first view, the automatic camera and the close-ups show all the furniture, in a wide and in a narrow window', () => {
  const places = [USER_PLACE, ...seats(10)]
  const sides = [-3, -2.5, -2, -1.5, -1, -0.5, 0, 0.5, 1, 1.5, 2, 2.5, 3]
  const follows = [0.5, 0.8, 1.1, 1.8, 3].flatMap((aspect) => {
    const there = places.map((place) => nearerTo(place, aspect, facing(place, 0)))
    const ways = there.flatMap((one) => there.flatMap((other) => [0.25, 0.5, 0.75].map((part) => between(one, other, part))))
    return [...sides.map((side) => wholeTable(aspect, side)), ...there, ...ways]
  })
  const views = [...follows, ...places.map(closeUp)]
  for (const name of FURNISHED) {
    for (const { camera } of views) {
      rooms[name].makeWay(camera)
      expect(rooms[name].pieces.every(({ visible }) => visible), `${name} ${camera.toArray()}`).toBe(true)
    }
  }
})

test('stg-10 behind any piece of furniture, the camera still sees the table', () => {
  for (const name of FURNISHED) {
    const { pieces } = rooms[name]
    for (const piece of pieces) {
      const middle = boxOf(piece).getCenter(new Vector3())
      expect(isInside(middle.clone().setY(1)), name).toBe(true)
      rooms[name].makeWay(middle)
      expect(piece.visible, name).toBe(false)
    }
    rooms[name].makeWay(wholeTable(1.5).camera)
  }
})

/** How different two colours look, by the numbers of Oklab. Black and white are 1 apart. */
function apart(one: number, other: number): number {
  const lab = (colour: number) => {
    const { r, g, b } = new Color(colour)
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    return new Vector3(
      0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
      1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
      0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    )
  }
  return lab(one).distanceTo(lab(other))
}

test('stg-10 every creature stands out from the floor, the carpet and the walls', () => {
  expect(apart(0x000000, 0xffffff)).toBeCloseTo(1)
  const creatures = (Object.keys(CAST) as Who[]).filter((who) => who !== 'user')
  expect(creatures).toHaveLength(10)
  for (const name of FURNISHED) {
    const { wall, floor, carpet } = THEMES[name]
    for (const [part, colour] of Object.entries({ wall, floor, carpet })) {
      for (const who of creatures) expect(apart(CAST[who].main, colour), `${who}, ${part}, ${name}`).toBeGreaterThan(0.11)
    }
  }
})

test('stg-10 the light on the table is as strong in every room, and almost white', () => {
  for (const name of NAMES) {
    const { sky, sun } = THEMES[name]
    expect([sky.strength, sun.strength], name).toEqual([SIMPLE.sky.strength, SIMPLE.sun.strength])
    for (const colour of [sky.above, sun.colour]) expect(apart(colour, 0xffffff), name).toBeLessThan(0.05)
  }
})

test('stg-10 the drawing hangs in the living room, and a room without its file still opens', async () => {
  const hanging = () => {
    let found = 0
    furnish('living_room').group.traverse((one) => {
      if (one instanceof Mesh && one.material instanceof MeshBasicMaterial && one.material.map) found++
    })
    return found
  }
  const quiet = vi.spyOn(console, 'error').mockImplementation(() => {})
  await loadSketch(async () => Promise.reject(new Error('no such file')))
  expect(quiet).toHaveBeenCalledOnce()
  quiet.mockRestore()
  expect([sketch(), hanging()]).toEqual([null, 0])

  const drawing = new Texture()
  await loadSketch(async () => drawing) // the next try works
  expect(sketch()).toBe(drawing)
  expect(hanging()).toBe(1)
})
