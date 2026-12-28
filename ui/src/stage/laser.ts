// The red laser from the eyes of the user (ELM-14). Two straight beams that meet at the target.

import { CylinderGeometry, Mesh, MeshBasicMaterial, SphereGeometry, Vector3 } from 'three'
import { laserAt } from './scene'
import type { Weapon } from './shooting'
import { withoutOutline } from './toon'

/** How thick a beam is in the middle and with its red light, in metres. */
const CORE = 0.012
const LIGHT = 0.05
const EYE = 0.075
const UP = new Vector3(0, 1, 0)

const light = (color: number, opacity: number) =>
  withoutOutline(new MeshBasicMaterial({ color, opacity, transparent: true, depthWrite: false }))

export class Laser implements Weapon {
  readonly parts: Mesh[]
  /** Along +y, from 0 to 1. */
  private readonly line = new CylinderGeometry(1, 1, 1, 12, 1).translate(0, 0.5, 0)
  private readonly ball = new SphereGeometry(1, 16, 12)
  private readonly core = light(0xffa59c, 1)
  private readonly red = light(0xff1020, 0.8)
  private readonly beams = [0, 1].map(() => [new Mesh(this.line, this.core), new Mesh(this.line, this.red)] as const)
  private readonly eyes = [0, 1].map(() => new Mesh(this.ball, this.red))
  /** Where the beams have come to. */
  private readonly end = new Mesh(this.ball, this.red)

  /** `from` says where the eyes are now. */
  constructor(
    private readonly from: () => Vector3[],
    private readonly to: Vector3,
  ) {
    for (const [core] of this.beams) core.renderOrder = 1 // over its own red light
    this.parts = [...this.beams.flat(), ...this.eyes, this.end]
  }

  show(time: number): void {
    const { glow, reach, strong } = laserAt(time)
    const shines = strong > 0.01 && reach > 0.01
    for (const [i, eye] of this.from().entries()) {
      const spot = this.eyes[i]!
      spot.visible = glow > 0.01
      spot.position.copy(eye)
      spot.scale.setScalar(EYE * glow)
      const way = this.to.clone().sub(eye)
      for (const [beam, thick] of [[this.beams[i]![0], CORE], [this.beams[i]![1], LIGHT]] as const) {
        beam.visible = shines
        beam.position.copy(eye)
        beam.scale.set(thick * strong, way.length() * reach, thick * strong)
        beam.quaternion.setFromUnitVectors(UP, way.clone().normalize())
      } // prettier-ignore
      this.end.position.copy(eye).addScaledVector(way, reach)
    }
    this.end.visible = shines
    this.end.scale.setScalar(0.12 * strong)
  }

  dispose(): void {
    for (const one of [this.line, this.ball, this.core, this.red]) one.dispose()
  }
}
