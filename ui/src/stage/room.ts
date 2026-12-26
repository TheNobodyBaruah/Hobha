// The room with its light and the table (STG-01).

import {
  BackSide,
  CircleGeometry,
  Color,
  CylinderGeometry,
  DirectionalLight,
  Group,
  HemisphereLight,
  Mesh,
  MeshBasicMaterial,
  type BufferGeometry,
} from 'three'
import type { Place } from './seats'
import { toon } from './toon'
import { ROOM } from './view'

const WALL = 0xf3dfc6

export function room(): { group: Group; background: Color } {
  const group = new Group()
  const add = (geometry: BufferGeometry, color: number, y: number) => {
    const mesh = new Mesh(geometry, toon(color))
    mesh.position.y = y
    mesh.receiveShadow = true
    group.add(mesh)
    return mesh
  }

  add(new CircleGeometry(ROOM.radius, 64), 0xd9b48f, 0).rotation.x = -Math.PI / 2
  add(new CircleGeometry(6.4, 64), 0xc98f76, 0.01).rotation.x = -Math.PI / 2 // a carpet
  // The walls are seen from inside. Light would draw a hard edge on them, which looks like a corner, so they
  // have none. There is no ceiling: the background has the same colour.
  const wall = (radius: number, height: number, color: number) => {
    const shape = new CylinderGeometry(radius, radius, height, 64, 1, true)
    const mesh = new Mesh(shape, new MeshBasicMaterial({ color, side: BackSide }))
    mesh.position.y = height / 2
    group.add(mesh)
  }
  wall(ROOM.radius, ROOM.height, WALL)
  wall(ROOM.radius - 0.05, 1.1, 0xb98a68)

  // Round shapes, pulled into an oval. The seats are 4.2 m and 2.4 m from the middle.
  const top = add(new CylinderGeometry(1, 1, 0.12, 64), 0x9a6238, 0.78)
  top.scale.set(3.2, 1, 1.45)
  const foot = add(new CylinderGeometry(0.45, 0.75, 0.72, 32), 0x7d4d2a, 0.36)
  foot.scale.set(2, 1, 1)
  top.castShadow = foot.castShadow = true

  group.add(new HemisphereLight(0xffffff, 0xc9a98c, 1.6))
  const sun = new DirectionalLight(0xffffff, 1.9)
  sun.position.set(4, 9, 6)
  sun.castShadow = true
  sun.shadow.mapSize.set(2048, 2048)
  sun.shadow.bias = -0.0005
  sun.shadow.normalBias = 0.03
  Object.assign(sun.shadow.camera, { left: -7, right: 7, top: 7, bottom: -7, near: 1, far: 25 })
  group.add(sun)
  return { group, background: new Color(WALL) }
}

const stoolShape = new CylinderGeometry(0.36, 0.28, 0.46, 32)
const stoolColour = toon(0xb5784a)

/** Without a back, so that tails and wings have room (STG-03). */
export function stool({ x, z }: Place): Mesh {
  const mesh = new Mesh(stoolShape, stoolColour)
  mesh.position.set(x, 0.23, z)
  mesh.castShadow = mesh.receiveShadow = true
  return mesh
}
