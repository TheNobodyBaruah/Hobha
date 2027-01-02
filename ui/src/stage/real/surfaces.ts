// The surfaces of the realistic room. Their light was calculated in Blender (`assets/blender/room/living.py`): one
// picture holds what the evening and the lamps give, and another what the fire gives. So the room looks as if light
// came from everywhere, and the graphics card only has to read two pictures. The light of the fire can still flicker.

import { Color, MeshStandardMaterial, type Texture, Vector2, Vector3 } from 'three'

/** What the numbers in the two pictures of light have to be multiplied with. The same as `MOST` in `living.py`. */
const MOST = { evening: '2.0', fire: '4.0' }
/** The middle of the picture of reflections, and the walls which it shows. */
export const MIRROR = new Vector3(0, 2.2, -2)
const WALLS = { from: 'vec3(-14.0, 0.0, -12.0)', to: 'vec3(14.0, 13.0, 12.0)' }

/** How strong both lights are now. All surfaces share these. */
export const lights = { evening: { value: new Color(1, 1, 1) }, fire: { value: new Color(1, 0.42, 0.13) } }

interface Surface {
  rough: number
  metal?: number
  /** How deep the bumps are. */
  deep?: number
}
const SURFACES: Record<string, Surface> = {
  planks: { rough: 0.36, deep: 0.5 },
  oak: { rough: 0.42, deep: 0.5 },
  plaster: { rough: 0.85 },
  stone: { rough: 0.55, deep: 0.7 },
  weave: { rough: 0.95, deep: 0.8 },
  carpet: { rough: 1 },
  clay: { rough: 0.9, deep: 1 },
  leaf: { rough: 0.5 },
  metal: { rough: 0.32, metal: 1 },
  bark: { rough: 0.95, deep: 1 },
}
/** Surfaces that have no pictures of their own. */
const SAME: Record<string, string> = { bark: 'oak' }

const BEGIN = `
  vec3 geometryPosition = -vViewPosition;
  vec3 geometryNormal = normal;
  vec3 geometryViewDir = normalize(vViewPosition);
  vec3 geometryClearcoatNormal = vec3(0.0);
  float dotNVms = saturate(dot(geometryNormal, geometryViewDir));
  material.dfg = textureLod(dfgLUT, vec2(material.roughness, dotNVms), 0.0).rg;
  vec3 irradiance = vec3(0.0), radiance = vec3(0.0), clearcoatRadiance = vec3(0.0);
`
/** The reflection is looked up where the ray meets a wall. Without this, a window in the floor would be elsewhere. */
const MAPS = `
  vec3 evening = texture2D(lightMap, vLightMapUv).rgb;
  vec3 fire = texture2D(fireMap, vLightMapUv).rgb;
  vec3 fallen = evening * evening * ${MOST.evening} * eveningLight * mix(0.42, 1.0, getShadowMask()) + fire * fire * ${MOST.fire} * fireLight;
  irradiance += PI * fallen;
  #if defined(USE_ENVMAP) && !defined(PLAIN)
    vec3 place = ((vec4(geometryPosition, 1.0) - viewMatrix[3]) * viewMatrix).xyz;
    vec3 way = normalize(mix(reflect(-geometryViewDir, geometryNormal), geometryNormal, pow4(material.roughness)));
    way = transformDirectionByInverseViewMatrix(way, viewMatrix);
    vec3 walls = (mix(${WALLS.from}, ${WALLS.to}, step(0.0, way)) - place) / way;
    vec3 seen = place + way * min(min(walls.x, walls.y), walls.z) - mirror;
    float open = clamp(dot(fallen, vec3(1.3)) + 0.1, 0.0, 1.0);
    radiance += textureLod(envMap, envMapRotation * seen, roughnessToMip(material.roughness)).rgb * envMapIntensity * open;
  #endif
`

export interface Lit {
  evening: Texture
  fire: Texture
}

/** One surface of the room. The lights of the stage do not touch it, but creatures throw their shadow on it. A plain one has no
 * bumps and mirrors nothing, which is much less work for the graphics card. */
export function surface(kind: string, picture: (name: string) => Texture | undefined, { evening, fire }: Lit, plain = false): MeshStandardMaterial {
  const { rough, metal = 0, deep = 0 } = SURFACES[kind] ?? { rough: 0.8 }
  const from = SAME[kind] ?? kind
  const material = new MeshStandardMaterial({
    name: kind,
    vertexColors: true,
    roughness: rough,
    metalness: plain ? 0 : metal, // metal without anything to mirror is black
    map: picture(from) ?? null,
    normalMap: (!plain && picture(`${from}-relief`)) || null,
    normalScale: new Vector2(deep, deep),
    lightMap: evening,
  })
  if (plain) material.defines = { ...material.defines, PLAIN: '' }
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, {
      fireMap: { value: fire },
      eveningLight: lights.evening,
      fireLight: lights.fire,
      mirror: { value: MIRROR },
    })
    const join = (at: string, more: string) => {
      if (!shader.fragmentShader.includes(at)) throw new Error(`three.js has no ${at} any more`)
      shader.fragmentShader = shader.fragmentShader.replace(at, more)
    }
    join('#include <common>', '#include <common>\nuniform sampler2D fireMap; uniform vec3 eveningLight, fireLight, mirror;')
    join('#include <shadowmap_pars_fragment>', '#include <shadowmap_pars_fragment>\n#include <shadowmask_pars_fragment>')
    join('#include <lights_fragment_begin>', BEGIN)
    join('#include <lights_fragment_maps>', MAPS)
  }
  material.customProgramCacheKey = () => 'room'
  return material
}
