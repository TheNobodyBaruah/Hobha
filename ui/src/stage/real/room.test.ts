// The files of the realistic room, without a graphics card. How it looks is seen only in the window.

import { Box3, type Group, Mesh, type MeshStandardMaterial, Vector3 } from 'three'
import { expect, test } from 'vitest'
import { finished, read } from '../model'
import { usualViews } from '../testing'
import { isInside, MARGIN, ROOM } from '../view'
import { WINDOWS } from './outside'
import { makeWay, standing } from './room'
import { creatureSurface } from './surfaces'

const files = import.meta.glob<string>(['../../../../assets/room/*.glb', '../../../../assets/models/clankcub.glb'], { query: '?inline', import: 'default', eager: true })
const pictures = Object.keys(import.meta.glob('../../../../assets/room/*.webp')).map((path) => path.split('/').at(-1)!.split('.')[0])
const file = (name: string) => {
  const text = atob(files[`../../../../assets/${name}.glb`]!.split(',')[1]!)
  return read(Uint8Array.from(text, (letter) => letter.charCodeAt(0)).buffer)
}
const meshes = (group: Awaited<ReturnType<typeof file>>) => {
  const all: Mesh[] = []
  group.traverse((one) => one instanceof Mesh && all.push(one))
  return all
}
const triangles = (all: Mesh[]) => all.reduce((sum, { geometry }) => sum + geometry.index!.count / 3, 0)

test('stg-10 the realistic room has every piece with its two kinds of pictures, and nothing on a wall is in the way', async () => {
  const room = await file('room/living')
  room.updateMatrixWorld(true)
  const names = room.children.map(({ name }) => name).sort()
  expect(names).toEqual([
    'armchair', 'armchair_front', 'carpet', 'front', 'lamp', 'lamp_front', 'lamp_front_shine', 'lamp_shine', 'left', 'piano_stool',
    'plant', 'plant_front', 'plant_right', 'right', 'room', 'room_shine', 'shell', 'side_table', 'sofa', 'table',
  ]) // prettier-ignore
  const all = meshes(room)
  expect(triangles(all), 'the owner allowed 80,000 until all characters are measured').toBeLessThan(80_000)
  const kinds = new Set(all.map(({ material }) => (material as MeshStandardMaterial).name))
  expect([...kinds].sort()).toEqual(['bark', 'carpet', 'clay', 'ember', 'glow', 'leaf', 'metal', 'oak', 'planks', 'plaster', 'stone', 'weave'])
  for (const { geometry, material } of all) {
    if (['ember', 'glow'].includes((material as MeshStandardMaterial).name)) continue
    expect(geometry.attributes.uv, 'for the surface').toBeDefined()
    expect(geometry.attributes.uv1, 'for its light').toBeDefined()
  }
  // The camera stays this far away from the walls, and the sill, the curtains and the fireplace never hide.
  for (const wall of ['room', 'left', 'right', 'front']) {
    let farthest = 0
    for (const mesh of meshes(room.children.find(({ name }) => name === wall) as never)) {
      const at = mesh.geometry.attributes.position!
      for (let i = 0; i < at.count; i++) {
        const near = Math.min(ROOM.width / 2 - Math.abs(at.getX(i)), ROOM.depth / 2 - Math.abs(at.getZ(i)), at.getY(i))
        farthest = Math.max(farthest, near)
      }
    }
    expect(farthest, wall).toBeLessThan(MARGIN + 0.02)
  }
})

test('stg-02 stg-10 what stands free in the realistic room is inside of it, touches nobody, and is seen in every usual view', async () => {
  const room: Group = await file('room/living')
  room.updateMatrixWorld(true)
  const free = standing(room)
  expect(free, 'two lamps are two things, and each has its light with it').toHaveLength(10)
  expect(free.map(({ parts }) => parts.length).sort()).toEqual([1, 1, 1, 1, 1, 1, 1, 1, 2, 2])
  const shown = () => free.every(({ parts }) => parts.every(({ visible }) => visible))
  for (const { box, parts } of free) {
    const { min, max } = box
    const name = parts[0]!.name
    expect(Math.max(-min.x, max.x), name).toBeLessThan(ROOM.width / 2)
    expect(Math.max(-min.z, max.z), name).toBeLessThan(ROOM.depth / 2)
    expect(min.x > 5.5 || max.x < -5.5 || min.z > 3.7 || max.z < -3.7, `${name} is away from the seats`).toBe(true)
    // Somebody who turns the camera into it sees the table and not its inside.
    const middle = box.getCenter(new Vector3())
    middle.y = Math.max(0.45, middle.y) // the camera is never lower
    if (!isInside(middle)) continue
    makeWay(free, middle)
    expect(parts.some(({ visible }) => visible), name).toBe(false)
  }
  for (const { camera } of usualViews()) {
    makeWay(free, camera)
    expect(shown(), `${camera.toArray()}`).toBe(true)
  }
})

test('stg-10 each window of the realistic room has a view of its own, which fills its opening', () => {
  const inWall = { back: [0, 6.4], left: [5.8, 3.6], right: [6.8, 3.6], front: [7, 4.4] } as const // as in `living.py`
  for (const side of ['back', 'left', 'right', 'front'] as const) {
    const { at, wide } = WINDOWS[side]
    const along = side === 'back' || side === 'front' ? at[0] : at[2]
    expect([side, along]).toEqual([side, inWall[side][0]])
    expect(wide, side).toBeGreaterThan(inWall[side][1])
    for (const name of ['land', 'trees']) expect(pictures, side).toContain(side === 'back' ? name : `${name}-${side}`)
  }
  expect(new Set(Object.values(WINDOWS).map(({ other }) => other)).size, 'no two have the same clouds').toBe(4)
})

test('stg-11 the finer Clankcub has all parts that move, and the same height as the drawn one', async () => {
  const [fine, drawn] = [await file('room/clankcub-fine'), await file('models/clankcub')]
  const figure = finished('clankcub', fine, undefined, (kind) => creatureSurface(kind, true, null))
  expect(triangles(meshes(figure.group as never))).toBeLessThan(55_000)
  figure.dispose()
  const high = (one: typeof fine) => new Box3().setFromObject(one).max.y
  expect(Math.abs(high(fine) - high(drawn))).toBeLessThan(0.05)
})
