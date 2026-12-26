// The room with its light and the table (STG-01).

import {
  CircleGeometry,
  Color,
  CylinderGeometry,
  DirectionalLight,
  Group,
  HemisphereLight,
  Mesh,
  PlaneGeometry,
  type BufferGeometry,
} from 'three'
import type { Place } from './seats'
import type { Theme } from './theme'
import { toon, withoutOutline } from './toon'
import { ROOM } from './view'

export function room(theme: Theme): { group: Group; background: Color } {
  const group = new Group()
  const { width, depth, height } = ROOM
  const add = (geometry: BufferGeometry, material: ReturnType<typeof toon>, y: number) => {
    const mesh = new Mesh(geometry, material)
    mesh.position.y = y
    mesh.receiveShadow = true
    group.add(mesh)
    return mesh
  }

  // A plane is seen only from its front. All of these look into the room.
  add(new PlaneGeometry(width, depth), withoutOutline(toon(theme.floor)), 0).rotation.x = -Math.PI / 2
  const carpet = add(new CircleGeometry(1, 64), withoutOutline(toon(theme.carpet)), 0.01)
  carpet.rotation.x = -Math.PI / 2
  carpet.scale.set(6.6, 4.8, 1)
  for (const [turn, long, away] of [
    [0, width, depth / 2],
    [Math.PI, width, depth / 2],
    [Math.PI / 2, depth, width / 2],
    [-Math.PI / 2, depth, width / 2],
  ] as const) {
    for (const [high, colour, nearer] of [
      [height, theme.wall, 0],
      [0.7, theme.skirting, 0.03],
    ] as const) {
      const wall = add(new PlaneGeometry(long, high), withoutOutline(toon(colour)), high / 2)
      wall.rotation.y = turn
      wall.position.x = -Math.sin(turn) * (away - nearer)
      wall.position.z = -Math.cos(turn) * (away - nearer)
    }
  }

  // Round shapes, pulled into an oval. The seats are 4.2 m and 2.4 m from the middle.
  const top = add(new CylinderGeometry(1, 1, 0.12, 64), toon(theme.table), 0.78)
  top.scale.set(3.2, 1, 1.45)
  const foot = add(new CylinderGeometry(0.45, 0.75, 0.72, 32), toon(theme.tableFoot), 0.36)
  foot.scale.set(2, 1, 1)
  top.castShadow = foot.castShadow = true

  group.add(new HemisphereLight(theme.sky.above, theme.sky.below, theme.sky.strength))
  const sun = new DirectionalLight(theme.sun.colour, theme.sun.strength)
  sun.position.set(4, 9, 6)
  sun.castShadow = true
  sun.shadow.mapSize.set(2048, 2048)
  sun.shadow.bias = -0.0005
  sun.shadow.normalBias = 0.03
  Object.assign(sun.shadow.camera, { left: -7, right: 7, top: 7, bottom: -7, near: 1, far: 25 })
  group.add(sun)
  return { group, background: new Color(theme.wall) }
}

/** Without a back, so that tails and wings have room (STG-03). */
export function stools(places: Place[], theme: Theme): Mesh[] {
  const shape = new CylinderGeometry(0.36, 0.28, 0.46, 32)
  const material = toon(theme.stool)
  return places.map(({ x, z }) => {
    const mesh = new Mesh(shape, material)
    mesh.position.set(x, 0.23, z)
    mesh.castShadow = mesh.receiveShadow = true
    return mesh
  })
}
