// The files of the realistic room, without a graphics card. How it looks is seen only in the window.

import { Box3, Mesh, type MeshStandardMaterial } from 'three'
import { expect, test } from 'vitest'
import { finished, read } from '../model'
import { MARGIN, ROOM } from '../view'
import { creatureSurface } from './surfaces'

const files = import.meta.glob<string>(['../../../../assets/room/*.glb', '../../../../assets/models/clankcub.glb'], { query: '?inline', import: 'default', eager: true })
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
  expect(names).toEqual(['armchair', 'carpet', 'lamp', 'lamp_shine', 'plant', 'room', 'room_shine', 'shell', 'sofa', 'table'])
  const all = meshes(room)
  expect(triangles(all)).toBeLessThan(46_000)
  const kinds = new Set(all.map(({ material }) => (material as MeshStandardMaterial).name))
  expect([...kinds].sort()).toEqual(['bark', 'carpet', 'clay', 'ember', 'glow', 'leaf', 'metal', 'oak', 'planks', 'plaster', 'stone', 'weave'])
  for (const { geometry, material } of all) {
    if (['ember', 'glow'].includes((material as MeshStandardMaterial).name)) continue
    expect(geometry.attributes.uv, 'for the surface').toBeDefined()
    expect(geometry.attributes.uv1, 'for its light').toBeDefined()
  }
  // The camera stays this far away from the walls, and the sill, the curtains and the fireplace never hide.
  const fixed = room.children.find(({ name }) => name === 'room')!
  for (const mesh of meshes(fixed as never)) {
    const at = mesh.geometry.attributes.position!
    for (let i = 0; i < at.count; i++) {
      const [x, y, z] = [at.getX(i), at.getY(i), at.getZ(i)]
      const near = Math.min(ROOM.width / 2 - Math.abs(x), ROOM.depth / 2 - Math.abs(z), y)
      expect(near).toBeLessThan(MARGIN + 0.02)
    }
  }
})

test('stg-11 the finer Clankcub has all parts that move, and the same height as the drawn one', async () => {
  const [fine, drawn] = [await file('room/clankcub-fine'), await file('models/clankcub')]
  const figure = finished('clankcub', fine, undefined, (kind) => creatureSurface(kind, true, null))
  expect(triangles(meshes(figure.group as never))).toBeLessThan(55_000)
  figure.dispose()
  const high = (one: typeof fine) => new Box3().setFromObject(one).max.y
  expect(Math.abs(high(fine) - high(drawn))).toBeLessThan(0.05)
})
