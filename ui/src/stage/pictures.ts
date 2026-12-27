// The owner's drawing, which hangs in the living room. It is the only picture file on the stage.

import { SRGBColorSpace, type Texture, TextureLoader } from 'three'
import file from '../../../assets/pictures/sketch.jpg'

/** How wide the drawing is when it is 1 high. */
export const SKETCH = 866 / 1200

let drawing: Texture | null = null
/** The drawing, or nothing as long as it could not be read. */
export const sketch = (): Texture | null => drawing

/** Reads the drawing once. It never fails: without it, the frame on the wall holds an empty paper. */
export async function loadSketch(
  load: (from: string) => Promise<Texture> = (from) => new TextureLoader().loadAsync(from),
): Promise<void> {
  if (drawing) return
  try {
    const read = await load(file)
    read.colorSpace = SRGBColorSpace
    read.anisotropy = 8 // sharp also when somebody looks at it from the side
    drawing = read
  } catch (error) {
    console.error('the drawing could not be read', error)
  }
}
