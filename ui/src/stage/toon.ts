// The drawn look of everything on the stage (STG-13): light falls in three steps, not smoothly.

import { DataTexture, MeshToonMaterial, NearestFilter, RedFormat, type ColorRepresentation } from 'three'

const steps = new DataTexture(new Uint8Array([110, 190, 255]), 3, 1, RedFormat)
steps.minFilter = steps.magFilter = NearestFilter
steps.needsUpdate = true

export const toon = (color: ColorRepresentation) => new MeshToonMaterial({ color, gradientMap: steps })
