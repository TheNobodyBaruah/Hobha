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
import { CAST, type Who } from './cast'
import { Creature, type Means } from './creature'
import { effectPictures, Effects, GLOBE_HIGH, loadEffects } from './effects'
import { Follow, type Move, moveTime } from './follow'
import type { Furniture } from './furniture'
import { towards } from './lives'
import { loadModels, modelOf } from './model'
import { loadSketch, sketch } from './pictures'
import { loudAt, type Moment, type Mood, type Voice } from './moods'
import { bubbleSpot, isAway, type Label, turnTo } from './overlay'
import { Pace } from './pace'
import { Powers, type Using } from './powers'
import { type Finish, FINISHES, REAL } from './quality'
import { room, stools } from './room'
import type { RealRoom } from './real/room'
import { aimAt, lookedAt, nobody, type Role, SCENE, sceneAt, shooterAt, type Shot, targetAt, userAt } from './scene'
import { seats, USER_PLACE, type Place } from './seats'
import { Shooting } from './shooting'
import { type Theme, THEMES } from './theme'
import { between, closeUp, facing, type Kept, keepInside, nearerTo, type Shown, sideOf, straight, TURN, turnBetween, turned, wholeTable, type View } from './view'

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
  /** The tools of the turn that is going on (STG-05). */
  using: Using[]
  /** The conversation goes on. If not, everyone sits still, and nothing has to be drawn. */
  runs: boolean
  /** It has ended, and is not just standing still. */
  over: boolean
}

export interface Options {
  /** Someone was clicked. */
  onpick: (id: string) => void
  /** The user has moved the camera, so it does not follow the speaker any more (STG-09). */
  onsteer: () => void
  /** For people who want less movement (UI-07). */
  calm: () => boolean
  /** Stays the same as long as the room is open (STG-07). */
  quality: Quality
  /** Stays the same too (STG-10). */
  theme: RoomTheme
  /** The realistic look (STG-16). There is only a living room for it. */
  realistic?: boolean
  /** Where the user left the camera before, or nothing for the whole table. */
  view: Kept | null
  /** The room has been slow for several seconds. Called at most once (STG-08). */
  onslow: () => void
}

const GLIDE_MS = 600
/** A click with an unsteady hand moves the mouse this far, in pixels, and is still a click. */
const UNSTEADY = 5
/** How long the last movements need to come to rest. */
const SETTLE_MS = 1500
/** The mouth goes on for this long after the last words. */
const TALK_MS = 450
const GLOW = 4
/** In the realistic look, a pause still shows the fire, but with fewer pictures. */
const PAUSE_MS = 50

interface Seated {
  avatar: Who
  creature: Creature
  place: Place
  /** Only for somebody who has used a tool. */
  effects?: Effects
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
  private scenery: Scenery = { moods: {}, speaker: null, said: 0, voice: null, scene: null, using: [], runs: false, over: false }
  /** The user only listens, and is here just for the scene of their own shot (ELM-14). */
  private visits = false
  /** What flies in the scene that is shown now, and who is in it. */
  private shooting: { who: string; what: Shooting } | null = null
  private readonly powers = new Powers()
  /** Never seen. It keeps the programs of the graphics card ready, so that the first tool does not stop the picture. */
  private readonly ready = new Effects(0xffffff)
  private lastWords = -Infinity
  private settled = 0
  private before = 0
  private readonly names = new Map<string, HTMLElement>()
  private readonly resized: ResizeObserver
  private readonly finish: Finish
  private readonly theme: Theme
  private readonly furniture: Pick<Furniture, 'makeWay'>
  private later = 0
  private readonly pace = new Pace()
  /** The next picture, if one was asked for. A still room is not drawn again and again. */
  private frame = 0
  private glide: { from: View; to: View; ms: number; way: typeof between; start: number | null } | null = null
  /** Where the camera was put last. */
  private placed: View = { camera: new Vector3(), target: new Vector3() }
  /** The automatic camera, while it is on. */
  private follows: Follow | null = null
  /** From which side of the table the automatic camera looks, or will look when it is there. */
  private side = 0
  /** Nobody has moved the camera, so it goes on showing the whole table when the window changes. */
  private untouched = true
  private pressed: { x: number; y: number; held: boolean; far: boolean } | null = null

  /** Reads the files first, so that nothing changes its shape while the user looks. Fails if this computer cannot
   * show 3D. */
  static async open(canvas: HTMLCanvasElement, options: Options): Promise<Stage> {
    await Promise.all([loadModels(), loadEffects(), options.theme === 'living_room' && loadSketch()])
    const real = options.realistic && options.theme === 'living_room' ? await (await import('./real/room')).openRealRoom(REAL[options.quality]) : null
    return new Stage(canvas, options, real)
  }

  private constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly options: Options,
    private readonly real: RealRoom | null,
  ) {
    this.finish = (real ? REAL : FINISHES)[options.quality]
    this.renderer = new WebGLRenderer({ canvas, antialias: this.finish.smooth })
    this.renderer.shadowMap.enabled = this.finish.shadows !== null
    if (this.finish.shadows !== null) this.renderer.shadowMap.type = this.finish.shadows
    this.lines = new OutlineEffect(this.renderer, { defaultThickness: 0.0032, defaultColor: [0.09, 0.06, 0.05] })
    this.lines.enabled = this.finish.outlines
    this.theme = THEMES[options.theme]
    const { group, background, furniture } = real ? { group: real.group, background: real.background, furniture: real } : room(this.theme)
    this.furniture = furniture
    this.scene.background = background
    this.scene.add(group)
    real?.prepare(this.renderer, this.scene, this.camera.position)
    this.scene.add(this.stools, this.people, this.glow)

    this.scene.add(this.ready.warm().group)
    this.renderer.compile(this.ready.group, this.camera, this.scene)
    for (const one of effectPictures()) this.renderer.initTexture(one)
    this.scene.remove(this.ready.group)

    this.controls = new OrbitControls(this.camera, canvas)
    this.controls.mouseButtons = { LEFT: MOUSE.ROTATE, MIDDLE: MOUSE.DOLLY, RIGHT: MOUSE.PAN }
    this.controls.minDistance = TURN.nearest
    this.controls.maxDistance = TURN.farthest
    this.controls.minPolarAngle = TURN.highest
    this.controls.maxPolarAngle = TURN.lowest
    this.controls.addEventListener('start', this.stopGliding)
    this.controls.addEventListener('change', this.moved)

    canvas.addEventListener('pointerdown', this.down)
    canvas.addEventListener('pointermove', this.drag)
    canvas.addEventListener('pointerup', this.up)
    canvas.addEventListener('pointercancel', this.up)
    canvas.addEventListener('wheel', this.steer, { passive: true })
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

  /** Where the user has put the camera, or nothing if it shows the whole table or follows the speaker. */
  view(): Kept | null {
    if (this.untouched || this.follows) return null
    const { camera, target } = this.glide?.to ?? { camera: this.camera.position, target: this.controls.target }
    return { camera: camera.toArray(), target: target.toArray() }
  }

  /** Who sits at the table. The user's stool stays when they only listen. */
  show(agents: Person[], userTakesPart: boolean): void {
    this.empty()
    const places = seats(agents.length)
    this.stools.add(...(this.real?.stools([USER_PLACE, ...places]) ?? stools([USER_PLACE, ...places], this.theme)))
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
    this.powers.hear(next.using, performance.now())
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

  /** Turns the automatic camera on or off (STG-09). Off, the camera stays where it is. */
  follow(on: boolean): void {
    if (on === (this.follows !== null)) return
    this.glide = null
    this.untouched = false
    this.follows = on ? new Follow() : null
    if (!this.follows) return
    // Before the first picture there is nothing to glide away from.
    this.lead(this.follows.begin(this.scenery, this.before === 0), performance.now())
  }

  focus(id: string): void {
    const one = this.seated.get(id)
    if (!one) return
    this.steer()
    this.goTo(closeUp(one.place), GLIDE_MS, straight)
  }

  reset(): void {
    this.steer()
    this.untouched = true
    const whole = this.whole()
    // From the other side of the table, the usual time would be a whirl.
    this.goTo(whole, GLIDE_MS * Math.max(1, turnBetween(this.here(), whole)))
  }

  dispose(): void {
    cancelAnimationFrame(this.frame)
    clearTimeout(this.later)
    this.real?.dispose()
    this.resized.disconnect()
    this.controls.dispose()
    this.canvas.removeEventListener('pointerdown', this.down)
    this.canvas.removeEventListener('pointermove', this.drag)
    this.canvas.removeEventListener('pointerup', this.up)
    this.canvas.removeEventListener('pointercancel', this.up)
    this.canvas.removeEventListener('wheel', this.steer)
    this.canvas.removeEventListener('click', this.click)
    this.canvas.removeEventListener('dblclick', this.doubleClick)
    this.canvas.removeEventListener('keydown', this.key)
    this.canvas.removeEventListener('webglcontextrestored', this.draw)
    this.empty()
    this.ready.dispose()
    for (const one of effectPictures()) one.dispose()
    sketch()?.dispose() // only its copy on the graphics card: the next stage makes a new one
    this.renderer.dispose()
    this.renderer.forceContextLoss() // a window can have only a few of them
  }

  private seat({ id, avatar }: Person, place: Place): void {
    const creature = new Creature(avatar, place, this.seated.size, this.means(avatar))
    creature.group.userData.id = id
    this.people.add(creature.group)
    this.seated.set(id, { avatar, creature, place })
  }

  /** In the realistic look, some have a finer model, and all are made of something that real light falls on (STG-16). */
  private means(who: Who): Means {
    const fine = this.real?.figures
    return { model: fine?.modelOf(who) ?? modelOf(who), solid: fine?.solid(who), wet: fine?.eyesOf(who) }
  }

  private empty(): void {
    this.endShooting()
    for (const { creature, effects } of this.seated.values()) {
      creature.dispose()
      if (effects) this.scene.remove(effects.group)
      effects?.dispose()
    }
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

  private whole(side = 0): View {
    return this.seeing(wholeTable(this.camera.aspect, side))
  }

  private seeing({ fov, ...view }: Shown): View {
    this.camera.fov = fov
    this.camera.updateProjectionMatrix()
    return view
  }

  private put(view: View): void {
    const { camera, target } = (this.placed = keepInside(view))
    this.camera.position.copy(camera)
    this.controls.target.copy(target)
    this.camera.lookAt(target)
    this.draw()
  }

  /** The automatic camera goes somewhere: to where it sees the speaker's face, or only back until it sees everyone. */
  private lead({ to, within }: Move, now: number): void {
    const here = this.here()
    const one = to === null ? undefined : this.seated.get(to)
    this.side = one ? facing(one.place, sideOf(here)) : sideOf(here)
    const view = this.framed(to)
    const ms = within ?? moveTime(turnBetween(here, view))
    if (ms > 0) this.follows?.arrives(now + ms) // when the room opens, the first speaker does not have to wait
    this.goTo(view, ms)
  }

  /** What the automatic camera sees of somebody, or of the whole table, from its side. */
  private framed(id: string | null): View {
    const one = id === null ? undefined : this.seated.get(id)
    return one ? this.seeing(nearerTo(one.place, this.camera.aspect, this.side)) : this.whole(this.side)
  }

  private here(): View {
    return { camera: this.camera.position.clone(), target: this.controls.target.clone() }
  }

  private goTo(to: View, ms: number, way = between): void {
    if (ms === 0 || this.options.calm()) {
      this.glide = null
      this.put(to)
      return
    }
    this.glide = { from: this.here(), to, ms, way, start: null }
    this.draw()
  }

  private readonly draw = (): void => {
    this.frame ||= requestAnimationFrame(this.render)
  }

  private readonly render = (now: number): void => {
    this.frame = 0
    const seconds = Math.min(0.1, Math.max(0, now - this.before) / 1000)
    this.before = now
    const move = this.follows?.next(this.scenery, now)
    if (move === 'wait') this.draw() // also if nothing else moves
    else if (move) this.lead(move, now)
    if (this.glide) this.step(now)
    const changes = this.act(now, seconds)
    const seen = this.canvas.clientWidth > 0
    if (seen) this.paint()
    // Only then one picture follows the other. In a pause there are few of them on purpose.
    if (!seen || !this.scenery.runs || document.hidden) this.pace.restart()
    else if (this.pace.isSlow(now)) this.options.onslow()
    const { scene, runs } = this.scenery
    if (runs || changes || now < this.settled || (scene?.goes && sceneAt(scene, now) < SCENE)) this.draw()
    else if (this.real && seen && !document.hidden && !this.options.calm()) {
      clearTimeout(this.later)
      this.later = window.setTimeout(this.draw, PAUSE_MS)
    }
  }

  private paint(): void {
    this.furniture.makeWay(this.camera.position)
    this.real?.show(this.options.calm() ? 0 : performance.now() / 1000, this.camera.position)
    this.lines.render(this.scene, this.camera)
    this.placeNames()
  }

  /** Everyone does a little more of what they are doing. Says if what belongs to a tool still comes or goes. */
  private act(now: number, seconds: number): boolean {
    let changes = this.powers.holds(now)
    const { moods, speaker, voice, runs } = this.scenery
    const calm = this.options.calm()
    // With less movement, faces and the words of the page tell what happens.
    const scene = calm ? null : this.scenery.scene
    const time = scene ? sceneAt(scene, now) / 1000 : 0
    this.visit(scene?.shooter === 'user')
    const talking = runs && now - this.lastWords < TALK_MS
    const heard = speaker === null ? undefined : this.seated.get(speaker)
    for (const [id, one] of this.seated) {
      const { creature, place } = one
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
      const effects = this.toolsOf(id, one, seconds, now, scene !== null)
      changes ||= effects !== undefined && effects.globe % 1 + effects.lift % 1 > 0
      creature.live(moment, looks ? turnTo(place, seen.place) : 0, seconds, role, target ? aimAt(place, target.place) : undefined, calm ? 0 : (effects?.lift ?? 0))
      effects?.show(moment.moves ? now / 1000 : 0, creature.top, creature.group.position.y)
    }
    this.shoot(scene, time) // after the others, because the laser begins at the eyes
    this.glow.intensity = towards(this.glow.intensity, heard ? GLOW : 0, seconds, 6)
    if (heard) this.glow.position.set(heard.place.x * 0.8, 2.5, heard.place.z * 0.8)
    return changes
  }

  /** What is seen around somebody who uses a tool. Nothing is made for it before. A shot goes before it (STG-04). */
  private toolsOf(id: string, one: Seated, seconds: number, now: number, shot: boolean): Effects | undefined {
    const [globe, lift] = [!shot && this.powers.has(id, 'globe', now), !shot && this.powers.has(id, 'lift', now)]
    if (!one.effects && (globe || lift)) {
      one.effects = new Effects(CAST[one.avatar].accent)
      one.effects.group.position.set(one.place.x, 0, one.place.z)
      this.scene.add(one.effects.group)
    }
    one.effects?.move({ globe, lift }, seconds)
    return one.effects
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
    const { from, to, ms, way } = this.glide!
    const start = (this.glide!.start ??= now)
    const part = Math.min(1, (now - start) / ms)
    const soft = part * part * (3 - 2 * part) // begins and ends slowly
    if (part === 1) this.glide = null
    this.put(way(from, to, soft))
  }

  private placeNames(): void {
    const { clientWidth: width, clientHeight: height } = this.canvas
    for (const [id, element] of this.names) {
      const one = this.seated.get(id)
      if (!one) element.style.visibility = 'hidden' // the page can be faster than the room
      if (!one) continue
      const point = new Vector3(one.place.x, one.creature.top + 0.12 + GLOBE_HIGH * (one.effects?.globe ?? 0), one.place.z).project(this.camera)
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
    if (this.untouched || this.follows) {
      this.glide = null
      this.put(this.follows ? this.framed(this.follows.shows) : this.whole())
    }
    // A new size empties the picture. Without this, the room would be blank until the next one is drawn.
    if (this.seated.size) this.paint()
    this.draw()
  }

  /** The mouse is pressed. That alone does not stop the automatic camera, because it can be a click on a figure. */
  private readonly stopGliding = (): void => {
    if (!this.follows) this.glide = null
  }

  /** From now on the camera belongs to the user (STG-09). */
  private readonly steer = (): void => {
    this.follows = null
    this.glide = null
    this.untouched = false
    this.options.onsteer()
  }

  /** The user moved the camera. The controls know nothing about the walls. */
  private readonly moved = (): void => {
    if (this.follows && this.pressed?.held && !this.pressed.far) return this.put(this.placed)
    this.steer()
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
    this.pressed = { x, y, held: true, far: false }
  }

  /** Comes before the controls hear of it, because they listen farther outside. */
  private readonly drag = ({ clientX, clientY }: PointerEvent): void => {
    if (!this.pressed?.held) return
    this.pressed.far ||= Math.hypot(clientX - this.pressed.x, clientY - this.pressed.y) > UNSTEADY
  }

  private readonly up = (): void => {
    if (this.pressed) this.pressed.held = false
  }

  private readonly click = (event: MouseEvent): void => {
    const { x, y } = this.pressed ?? { x: event.clientX, y: event.clientY }
    if (Math.hypot(event.clientX - x, event.clientY - y) > UNSTEADY) return // the end of a drag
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
    this.steer()
    this.put(turned({ camera: this.camera.position, target: this.controls.target }, { around, up, nearer }))
  }
}
