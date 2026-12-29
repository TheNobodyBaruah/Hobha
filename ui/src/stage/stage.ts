// The 3D stage. It only shows what it is given, and changes nothing in the conversation (STG-06).
// Nothing here knows Svelte (PRD section 4.1).

import {
  Group,
  Mesh,
  MOUSE,
  type Object3D,
  PerspectiveCamera,
  PointLight,
  Raycaster,
  Scene,
  Vector2,
  Vector3,
  WebGLRenderer,
} from 'three'
import { OrbitControls } from 'three/addons/controls/OrbitControls.js'
import { OutlineEffect } from 'three/addons/effects/OutlineEffect.js'
import type { Quality } from '../generated/Quality'
import type { RoomTheme } from '../generated/RoomTheme'
import type { Who } from './cast'
import { Creature } from './creature'
import type { Furniture } from './furniture'
import { towards } from './lives'
import { loadModels } from './model'
import { loadSketch, sketch } from './pictures'
import { loudAt, type Moment, type Mood, type Voice } from './moods'
import { bubbleSpot, isAway, type Label, turnTo } from './overlay'
import { Pace } from './pace'
import { type Finish, FINISHES } from './quality'
import { room, stools } from './room'
import { aimAt, lookedAt, nobody, type Role, SCENE, sceneAt, shooterAt, type Shot, targetAt, userAt } from './scene'
import { seats, USER_PLACE, type Place } from './seats'
import { Shooting } from './shooting'
import { type Theme, THEMES } from './theme'
import { closeUp, type Kept, keepInside, TURN, turned, wholeTable, type View } from './view'

export interface Person {
  id: string
  avatar: Who
}

/** What is happening in the conversation. */
export interface Scenery {
  /** What each agent is doing. */
  moods: Record<string, Mood>
  /** Whose turn it is. */
  speaker: string | null
  /** How much has been said in this turn. When it grows, the mouth moves. */
  said: number
  /** The sentence that the speaker says aloud now, or `null` if there are only written words (VOI-03). */
  voice: Voice | null
  /** The scene of a shot (ELM-07). It goes on by itself, also when the conversation stands still. */
  scene: Shot | null
  /** The conversation goes on. If not, everyone sits still, and nothing has to be drawn. */
  runs: boolean
}

export interface Options {
  /** Someone was clicked. */
  onpick: (id: string) => void
  /** For people who want less movement (UI-07). */
  calm: () => boolean
  /** Stays the same as long as the room is open (STG-07). */
  quality: Quality
  /** Stays the same too (STG-10). */
  theme: RoomTheme
  /** Where the user left the camera before, or nothing for the whole table. */
  view: Kept | null
  /** The room has been slow for several seconds. Called at most once (STG-08). */
  onslow: () => void
}

const GLIDE_MS = 600
/** How long the last movements need to come to rest. */
const SETTLE_MS = 1500
/** The mouth goes on for this long after the last words. */
const TALK_MS = 450
const GLOW = 4

interface Seated {
  avatar: Who
  creature: Creature
  place: Place
}

export class Stage {
  private readonly renderer: WebGLRenderer
  /** Draws everything twice, the first time as dark lines around it (STG-13). */
  private readonly lines: OutlineEffect
  private readonly scene = new Scene()
  private readonly camera = new PerspectiveCamera(42, 1, 0.1, 60)
  private readonly controls: OrbitControls
  private readonly people = new Group()
  private readonly stools = new Group()
  private readonly seated = new Map<string, Seated>()
  /** The soft light on whoever speaks. */
  private readonly glow = new PointLight(0xffd9a0, 0, 4.5, 1.1)
  private bubble: HTMLElement | null = null
  private scenery: Scenery = { moods: {}, speaker: null, said: 0, voice: null, scene: null, runs: false }
  /** The user only listens, and is here just for the scene of their own shot (ELM-14). */
  private visits = false
  /** What flies in the scene that is shown now, and who is in it. */
  private shooting: { who: string; what: Shooting } | null = null
  private lastWords = -Infinity
  private settled = 0
  private before = 0
  private readonly names = new Map<string, HTMLElement>()
  private readonly resized: ResizeObserver
  private readonly finish: Finish
  private readonly theme: Theme
  private readonly furniture: Furniture
  private readonly pace = new Pace()
  /** The next picture, if one was asked for. A still room is not drawn again and again. */
  private frame = 0
  private glide: { from: View; to: View; start: number | null } | null = null
  /** Nobody has moved the camera, so it goes on showing the whole table when the window changes. */
  private untouched = true
  private pressed: { x: number; y: number } | null = null

  /** Reads the files first, so that nothing changes its shape while the user looks. Fails if this computer cannot
   * show 3D. */
  static async open(canvas: HTMLCanvasElement, options: Options): Promise<Stage> {
    await Promise.all([loadModels(), options.theme === 'living_room' && loadSketch()])
    return new Stage(canvas, options)
  }

  private constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly options: Options,
  ) {
    this.finish = FINISHES[options.quality]
    this.renderer = new WebGLRenderer({ canvas, antialias: this.finish.smooth })
    this.renderer.shadowMap.enabled = this.finish.shadows !== null
    if (this.finish.shadows !== null) this.renderer.shadowMap.type = this.finish.shadows
    this.lines = new OutlineEffect(this.renderer, { defaultThickness: 0.0032, defaultColor: [0.09, 0.06, 0.05] })
    this.lines.enabled = this.finish.outlines
    this.theme = THEMES[options.theme]
    const { group, background, furniture } = room(this.theme)
    this.furniture = furniture
    this.scene.background = background
    this.scene.add(group, this.stools, this.people, this.glow)

    this.controls = new OrbitControls(this.camera, canvas)
    this.controls.mouseButtons = { LEFT: MOUSE.ROTATE, MIDDLE: MOUSE.DOLLY, RIGHT: MOUSE.PAN }
    this.controls.minDistance = TURN.nearest
    this.controls.maxDistance = TURN.farthest
    this.controls.minPolarAngle = TURN.highest
    this.controls.maxPolarAngle = TURN.lowest
    this.controls.addEventListener('start', this.stopGliding)
    this.controls.addEventListener('change', this.moved)

    canvas.addEventListener('pointerdown', this.down)
    canvas.addEventListener('click', this.click)
    canvas.addEventListener('dblclick', this.doubleClick)
    canvas.addEventListener('keydown', this.key)
    canvas.addEventListener('webglcontextrestored', this.draw)
    this.resized = new ResizeObserver(this.resize)
    this.resized.observe(canvas.parentElement ?? canvas)
    this.resize()
    if (options.view) {
      this.untouched = false
      this.put({ camera: new Vector3(...options.view.camera), target: new Vector3(...options.view.target) })
    }
  }

  /** Where the user has put the camera, or nothing if it still shows the whole table. */
  view(): Kept | null {
    if (this.untouched) return null
    const { camera, target } = this.glide?.to ?? { camera: this.camera.position, target: this.controls.target }
    return { camera: camera.toArray(), target: target.toArray() }
  }

  /** Who sits at the table. The user's stool stays when they only listen. */
  show(agents: Person[], userTakesPart: boolean): void {
    this.empty()
    const places = seats(agents.length)
    this.stools.add(...stools([USER_PLACE, ...places], this.theme))
    if (userTakesPart) this.seat({ id: 'user', avatar: 'user' }, USER_PLACE)
    for (const [i, place] of places.entries()) this.seat(agents[i]!, place)
    this.pace.restart()
    this.wake()
  }

  /** What happens now. The stage finds the way there by itself, so that nobody jumps. */
  play(next: Scenery): void {
    const before = this.scenery
    if (next.speaker === before.speaker && next.said > before.said) this.lastWords = performance.now()
    if (next.speaker !== before.speaker && next.said > 0) this.lastWords = performance.now()
    this.scenery = next
    this.wake()
  }

  /** The page writes what the speaker says into this, and the stage puts it above the speaker. */
  say(element: HTMLElement): () => void {
    this.bubble = element
    this.draw()
    return () => {
      if (this.bubble === element) this.bubble = null
    }
  }

  /** The page writes the names, so that they are read out and can be reached with the keyboard. */
  name(id: string, element: HTMLElement): () => void {
    this.names.set(id, element)
    this.draw()
    return () => this.names.delete(id)
  }

  focus(id: string): void {
    const one = this.seated.get(id)
    if (!one) return
    this.untouched = false
    this.goTo(closeUp(one.place))
  }

  reset(): void {
    this.untouched = true
    this.goTo(this.whole())
  }

  dispose(): void {
    cancelAnimationFrame(this.frame)
    this.resized.disconnect()
    this.controls.dispose()
    this.canvas.removeEventListener('pointerdown', this.down)
    this.canvas.removeEventListener('click', this.click)
    this.canvas.removeEventListener('dblclick', this.doubleClick)
    this.canvas.removeEventListener('keydown', this.key)
    this.canvas.removeEventListener('webglcontextrestored', this.draw)
    this.empty()
    sketch()?.dispose() // only its copy on the graphics card: the next stage makes a new one
    this.renderer.dispose()
    this.renderer.forceContextLoss() // a window can have only a few of them
  }

  private seat({ id, avatar }: Person, place: Place): void {
    const creature = new Creature(avatar, place, this.seated.size)
    creature.group.userData.id = id
    this.people.add(creature.group)
    this.seated.set(id, { avatar, creature, place })
  }

  private empty(): void {
    this.endShooting()
    for (const { creature } of this.seated.values()) creature.dispose()
    for (const stool of this.stools.children) if (stool instanceof Mesh) stool.geometry.dispose()
    this.people.clear()
    this.stools.clear()
    this.seated.clear()
    this.visits = false
  }

  /** Draws until everything has come to rest, or as long as the conversation runs. */
  private wake(): void {
    this.settled = performance.now() + SETTLE_MS
    this.draw()
  }

  private whole(): View {
    const { fov, ...view } = wholeTable(this.camera.aspect)
    this.camera.fov = fov
    this.camera.updateProjectionMatrix()
    return view
  }

  private put(view: View): void {
    const { camera, target } = keepInside(view)
    this.camera.position.copy(camera)
    this.controls.target.copy(target)
    this.camera.lookAt(target)
    this.draw()
  }

  private goTo(to: View): void {
    if (this.options.calm()) {
      this.glide = null
      this.put(to)
      return
    }
    const from = { camera: this.camera.position.clone(), target: this.controls.target.clone() }
    this.glide = { from, to, start: null }
    this.draw()
  }

  private readonly draw = (): void => {
    this.frame ||= requestAnimationFrame(this.render)
  }

  private readonly render = (now: number): void => {
    this.frame = 0
    const seconds = Math.min(0.1, Math.max(0, now - this.before) / 1000)
    this.before = now
    if (this.glide) this.step(now)
    this.act(now, seconds)
    const seen = this.canvas.clientWidth > 0
    if (seen) this.paint()
    // Only then one picture follows the other. In a pause there are few of them on purpose.
    if (!seen || !this.scenery.runs || document.hidden) this.pace.restart()
    else if (this.pace.isSlow(now)) this.options.onslow()
    const { scene, runs } = this.scenery
    if (runs || now < this.settled || (scene?.goes && sceneAt(scene, now) < SCENE)) this.draw()
  }

  private paint(): void {
    this.furniture.makeWay(this.camera.position)
    this.lines.render(this.scene, this.camera)
    this.placeNames()
  }

  /** Everyone does a little more of what they are doing. */
  private act(now: number, seconds: number): void {
    const { moods, speaker, voice, runs } = this.scenery
    const calm = this.options.calm()
    // With less movement, faces and the words of the page tell what happens.
    const scene = calm ? null : this.scenery.scene
    const time = scene ? sceneAt(scene, now) / 1000 : 0
    this.visit(scene?.shooter === 'user')
    const talking = runs && now - this.lastWords < TALK_MS
    const heard = speaker === null ? undefined : this.seated.get(speaker)
    for (const [id, { creature, place }] of this.seated) {
      const mood = moods[id] ?? (moods[speaker ?? ''] === 'speaking' ? 'listening' : 'idle')
      const role = this.roleOf(id, mood, scene, time)
      const acts = id === scene?.shooter || id === scene?.target
      const seen = scene ? this.seated.get(lookedAt(scene, time)) : heard
      const looks = seen && seen.place !== place && id !== scene?.shooter && role.mood !== 'eliminated' && !calm
      const moment: Moment = {
        time: acts ? time : runs ? now / 1000 : 0,
        mood: role.mood,
        talking: talking && id === speaker,
        loud: voice && id === speaker ? loudAt(voice, now) : undefined,
        moves: (runs || acts) && !calm,
        empty: id === 'user',
        blinks: runs,
      }
      const target = acts && scene ? this.seated.get(scene.target) : undefined
      creature.live(moment, looks ? turnTo(place, seen.place) : 0, seconds, role, target ? aimAt(place, target.place) : undefined)
    }
    this.shoot(scene, time) // after the others, because the laser begins at the eyes
    this.glow.intensity = towards(this.glow.intensity, heard ? GLOW : 0, seconds, 6)
    if (heard) this.glow.position.set(heard.place.x * 0.8, 2.5, heard.place.z * 0.8)
  }

  private roleOf(id: string, mood: Mood, scene: Shot | null, time: number): Role {
    if (id === scene?.shooter) return id === 'user' ? userAt(time, this.visits) : shooterAt(time)
    if (id === scene?.target) return targetAt(time)
    return nobody(mood)
  }

  /** Brings the user to the table for a scene, and away again. Everyone else stays. */
  private visit(fires: boolean): void {
    if (fires && !this.seated.has('user')) {
      this.seat({ id: 'user', avatar: 'user' }, USER_PLACE)
      this.visits = true
    } else if (!fires && this.visits) {
      this.endShooting()
      const user = this.seated.get('user')!
      this.people.remove(user.creature.group)
      user.creature.dispose()
      this.seated.delete('user')
      this.visits = false
    }
  }

  /** Shows what flies. It is made when a scene begins, and thrown away after it. */
  private shoot(scene: Shot | null, time: number): void {
    const who = scene ? `${scene.shooter} ${scene.target}` : ''
    if (this.shooting && this.shooting.who !== who) this.endShooting()
    if (!scene) return
    if (!this.shooting) {
      const [shooter, target] = [this.seated.get(scene.shooter), this.seated.get(scene.target)]
      if (!shooter || !target) return
      const others = [...this.seated.values()].filter((one) => one !== shooter && one !== target).map(({ place }) => place)
      const what = new Shooting(shooter, target.place, others)
      this.scene.add(what.group)
      this.shooting = { who, what }
    }
    this.shooting.what.show(time)
  }

  private endShooting(): void {
    if (!this.shooting) return
    this.scene.remove(this.shooting.what.group)
    this.shooting.what.dispose()
    this.shooting = null
  }

  private step(now: number): void {
    const { from, to } = this.glide!
    const start = (this.glide!.start ??= now)
    const part = Math.min(1, (now - start) / GLIDE_MS)
    const soft = part * part * (3 - 2 * part) // begins and ends slowly
    if (part === 1) this.glide = null
    this.put({ camera: from.camera.clone().lerp(to.camera, soft), target: from.target.clone().lerp(to.target, soft) })
  }

  private placeNames(): void {
    const { clientWidth: width, clientHeight: height } = this.canvas
    for (const [id, element] of this.names) {
      const one = this.seated.get(id)
      if (!one) element.style.visibility = 'hidden' // the page can be faster than the room
      if (!one) continue
      const point = new Vector3(one.place.x, one.creature.top + 0.12, one.place.z).project(this.camera)
      element.style.visibility = point.z < 1 ? 'visible' : 'hidden' // not if it is behind the camera
      element.style.zIndex = String(Math.round((1 - point.z) * 10_000)) // the nearest is on top
      const [x, y] = [((point.x + 1) / 2) * width, ((1 - point.y) / 2) * height]
      element.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, -50%)`
      if (id === this.scenery.speaker) this.placeBubble(point.z < 1 ? { x, y, width: element.offsetWidth } : null)
    }
  }

  private placeBubble(name: Label | null): void {
    if (!this.bubble) return
    const { classList, style } = this.bubble
    const stage = { width: this.canvas.clientWidth, height: this.canvas.clientHeight }
    classList.toggle('away', isAway(name, stage)) // first, because it makes the bubble higher
    const bubble = { width: this.bubble.offsetWidth, height: this.bubble.offsetHeight }
    const { left, top, tail } = bubbleSpot(name, bubble, stage)
    style.transform = `translate(${left.toFixed(1)}px, ${top.toFixed(1)}px)`
    style.setProperty('--tail', `${(tail ?? 0).toFixed(1)}px`)
    classList.toggle('beside', tail === null)
  }

  private readonly resize = (): void => {
    const { clientWidth: width, clientHeight: height } = this.canvas.parentElement ?? this.canvas
    if (!width || !height) return // a narrow window can hide the stage
    this.pace.restart()
    this.renderer.setPixelRatio(Math.min(this.finish.sharpest, devicePixelRatio))
    this.renderer.setSize(width, height, false)
    this.camera.aspect = width / height
    this.camera.updateProjectionMatrix()
    if (this.untouched) {
      this.glide = null
      this.put(this.whole())
    }
    // A new size empties the picture. Without this, the room would be blank until the next one is drawn.
    if (this.seated.size) this.paint()
    this.draw()
  }

  private readonly stopGliding = (): void => {
    this.glide = null
  }

  /** The user moved the camera. The controls know nothing about the walls. */
  private readonly moved = (): void => {
    this.untouched = false
    this.put({ camera: this.camera.position, target: this.controls.target })
  }

  private at(event: MouseEvent): string | null {
    const { left, top, width, height } = this.canvas.getBoundingClientRect()
    const point = new Vector2(((event.clientX - left) / width) * 2 - 1, 1 - ((event.clientY - top) / height) * 2)
    const ray = new Raycaster()
    ray.setFromCamera(point, this.camera)
    let one: Object3D | null = ray.intersectObjects(this.people.children.filter(({ visible }) => visible))[0]?.object ?? null
    while (one && !one.userData.id) one = one.parent
    return one?.userData.id ?? null
  }

  private readonly down = ({ clientX: x, clientY: y }: PointerEvent): void => {
    this.pressed = { x, y }
  }

  private readonly click = (event: MouseEvent): void => {
    const { x, y } = this.pressed ?? { x: event.clientX, y: event.clientY }
    if (Math.hypot(event.clientX - x, event.clientY - y) > 5) return // the end of a drag
    const id = this.at(event)
    if (id) this.options.onpick(id)
  }

  private readonly doubleClick = (event: MouseEvent): void => {
    const id = this.at(event)
    if (id) this.focus(id)
  }

  private readonly key = (event: KeyboardEvent): void => {
    if (event.ctrlKey || event.altKey || event.metaKey) return
    const around = { ArrowLeft: -0.1, ArrowRight: 0.1 }[event.key] ?? 0
    const up = { ArrowUp: 0.08, ArrowDown: -0.08 }[event.key] ?? 0
    const nearer = { '+': 0.9, '=': 0.9, '-': 1 / 0.9 }[event.key] ?? 1
    if (!around && !up && nearer === 1) return
    event.preventDefault()
    this.untouched = false
    this.stopGliding()
    this.put(turned({ camera: this.camera.position, target: this.controls.target }, { around, up, nearer }))
  }
}
