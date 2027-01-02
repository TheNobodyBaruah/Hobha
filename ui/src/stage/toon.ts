// The drawn look of everything on the stage (STG-13): light falls in three steps, not smoothly, and
// dark lines go around every shape.

import {
  DataTexture,
  MeshBasicMaterial,
  MeshToonMaterial,
  NearestFilter,
  RedFormat,
  type ColorRepresentation,
  type Material,
  type MeshStandardMaterial,
} from 'three'

const steps = new DataTexture(new Uint8Array([110, 190, 255]), 3, 1, RedFormat)
steps.minFilter = steps.magFilter = NearestFilter
steps.needsUpdate = true

export const toon = (color: ColorRepresentation) => new MeshToonMaterial({ color, gradientMap: steps })

/** For shapes that carry a colour of their own at every corner. */
export const painted = new MeshToonMaterial({ vertexColors: true, gradientMap: steps })

/** The same for finished models. three.js prepares a material for things with bones or without, not for both. */
export const skin = new MeshToonMaterial({ vertexColors: true, gradientMap: steps })

/** How much of its light a material shows, from 0 to 1, and how much it shines by itself. */
export function lit(material: MeshToonMaterial | MeshStandardMaterial, own: number, more: number): void {
  material.color.setScalar(own)
  material.emissive.setScalar(more)
}

/** three.js draws the lines, and looks here for what to leave out. */
export function withoutOutline<M extends Material>(material: M): M {
  material.userData.outlineParameters = { visible: false }
  return material
}

/** For flames, screens and the sky behind a window. It is as bright as its colour, and lights nothing else. */
export const bright = withoutOutline(new MeshBasicMaterial({ vertexColors: true }))
