// Three.js viewport: design view and printer simulation share one renderer.
import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { floats, indices, type Machine, type MeshData } from './core'

THREE.Object3D.DEFAULT_UP.set(0, 0, 1)
export type Style = 'solid' | 'wire' | 'clear'
export type View = 'iso' | 'front' | 'side' | 'top'

export interface SimData {
  count: number; z_offset: number; start: { x: number; y: number; z: number; b: number; c: number }
  t0: Float32Array; t1: Float32Array; x: Float32Array; y: Float32Array; z: Float32Array; b: Float32Array; c: Float32Array; e: Float32Array; f: Float32Array
  kind: Float32Array; pass: Float32Array; line: Float32Array; w: Float32Array; h: Float32Array
  table_speed: Float32Array; flow: Float32Array; speed: Float32Array; clearance: Float32Array
}
export const KINDS = ['Travel', 'Retract', 'Prime', 'Brim', 'Mandrel', 'Winding', 'Step over']
export type ColorBy = 'kind' | 'pass' | 'speed' | 'flow' | 'clearance' | 'tilt' | 'time'
// Categorical slots from the validated palette (orange, blue, aqua).
const KIND_COLOR: Record<number, number> = { 2: 0x00a888, 3: 0x7d858c, 4: 0x7d858c, 5: 0xe76624 }
export const LOW = new THREE.Color(0x1d3f63), HIGH = new THREE.Color(0xa9d4ff)

export class Viewer {
  readonly el: HTMLCanvasElement
  private r: THREE.WebGLRenderer
  private scene = new THREE.Scene()
  private persp = new THREE.PerspectiveCamera(35, 1, 0.5, 5000)
  private ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, -3000, 5000)
  private cam: THREE.PerspectiveCamera | THREE.OrthographicCamera = this.persp
  private ctl: OrbitControls
  private mat = new THREE.MeshStandardMaterial({ color: 0xd9dde0, roughness: 0.55, metalness: 0.05, side: THREE.DoubleSide })
  private ghostMat = new THREE.MeshBasicMaterial({ color: 0x1fb6aa, transparent: true, opacity: 0.13, depthWrite: false })
  private design = new THREE.Group()
  private spring = new THREE.Mesh(new THREE.BufferGeometry(), this.mat)
  /** Inside of the wire in one flat colour: looks like a solid cut face. */
  private cut = new THREE.Mesh(this.spring.geometry, new THREE.MeshBasicMaterial({ color: 0x1fb6aa, side: THREE.BackSide }))
  private ghost = new THREE.Mesh(new THREE.BufferGeometry(), this.ghostMat)
  private center = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: 0x1fb6aa, depthTest: false }))
  private dims = new THREE.Group()
  private grid: THREE.GridHelper
  private axes = new THREE.AxesHelper(20)
  private clip = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0)
  // simulation
  private sim = new THREE.Group()
  private table = new THREE.Group()
  private carriage = new THREE.Group()
  private tilt = new THREE.Group()
  private beads: THREE.Mesh | null = null
  private machine: Machine | null = null
  private data: SimData | null = null
  private owner = new Uint32Array(0)
  private bounds = new THREE.Box3(new THREE.Vector3(-15, -15, 0), new THREE.Vector3(15, 15, 60))
  private dirty = true
  private raf = 0
  private after = new Set<() => void>()
  follow = false

  constructor(el: HTMLCanvasElement) {
    this.el = el
    this.r = new THREE.WebGLRenderer({ canvas: el, antialias: true, preserveDrawingBuffer: false })
    this.r.localClippingEnabled = true
    this.ctl = new OrbitControls(this.persp, el)
    this.ctl.addEventListener('change', () => this.touch())
    this.ctl.minDistance = 5
    this.ctl.maxDistance = 2500
    const key = new THREE.DirectionalLight(0xffffff, 2.2), fill = new THREE.DirectionalLight(0xbfd8ff, 0.8)
    key.position.set(-120, -200, 260)
    fill.position.set(200, 120, 60)
    this.scene.add(new THREE.HemisphereLight(0xffffff, 0x3a4148, 1.1), key, fill)
    this.grid = new THREE.GridHelper(200, 20)
    this.grid.rotation.x = Math.PI / 2
    this.axes.renderOrder = 2
    this.center.renderOrder = 3
    this.cut.visible = this.ghost.visible = this.center.visible = this.sim.visible = false
    this.design.add(this.spring, this.cut, this.ghost, this.center, this.dims, this.grid, this.axes)
    this.sim.add(this.table, this.carriage)
    this.carriage.add(this.tilt)
    this.scene.add(this.design, this.sim)
    new ResizeObserver(() => this.size()).observe(el.parentElement!)
    this.theme()
    this.size()
    this.view('iso')
    const loop = () => {
      this.raf = requestAnimationFrame(loop)
      if (this.dirty) {
        this.dirty = false
        this.r.render(this.scene, this.cam)
        this.after.forEach((f) => f())
      }
    }
    loop()
  }
  dispose() {
    cancelAnimationFrame(this.raf)
    this.ctl.dispose()
    this.r.dispose()
  }
  touch() { this.dirty = true }
  theme() {
    const css = getComputedStyle(document.documentElement)
    const c = (n: string) => new THREE.Color(css.getPropertyValue(n).trim())
    this.scene.background = c('--view')
    const m = this.grid.material as THREE.LineBasicMaterial
    m.vertexColors = false
    m.color = c('--grid')
    m.needsUpdate = true
    this.touch()
  }
  private size() {
    const p = this.el.parentElement!
    const w = Math.max(p.clientWidth, 10), h = Math.max(p.clientHeight, 10)
    this.r.setPixelRatio(Math.min(devicePixelRatio, 2))
    this.r.setSize(w, h, false)
    this.persp.aspect = w / h
    this.persp.updateProjectionMatrix()
    this.fitOrtho()
    this.touch()
  }
  private fitOrtho() {
    const s = this.box().getBoundingSphere(new THREE.Sphere()).radius * 1.15
    const a = this.persp.aspect
    Object.assign(this.ortho, { left: -s * Math.max(a, 1), right: s * Math.max(a, 1), top: s * Math.max(1, 1 / a), bottom: -s * Math.max(1, 1 / a) })
    this.ortho.updateProjectionMatrix()
  }
  private box() {
    if (!this.sim.visible || !this.machine) return this.bounds
    const top = this.data ? Math.max(...Array.from({ length: 200 }, (_, i) => this.data!.z[Math.floor((i / 200) * this.data!.count)])) : 60
    return new THREE.Box3(new THREE.Vector3(-90, -60, 0), new THREE.Vector3(110, 60, Math.min(top + 60, 190)))
  }
  view(v: View) {
    const b = this.box(), s = b.getBoundingSphere(new THREE.Sphere())
    const dir = { iso: [-0.55, -1, 0.5], front: [0, -1, 0], side: [1, 0, 0], top: [0, -0.0001, 1] }[v]
    const d = (s.radius * 1.12) / Math.sin((Math.min(this.persp.fov, this.persp.fov * this.persp.aspect) * Math.PI) / 360)
    this.ctl.target.copy(s.center)
    this.cam.position.copy(s.center).addScaledVector(new THREE.Vector3(...dir).normalize(), d)
    this.ortho.zoom = 1
    this.fitOrtho()
    this.ctl.update()
    this.touch()
  }
  projection(ortho: boolean) {
    const next = ortho ? this.ortho : this.persp
    if (next === this.cam) return
    next.position.copy(this.cam.position)
    this.cam = next
    this.ctl.object = next
    this.fitOrtho()
    this.ctl.update()
    this.touch()
  }
  style(s: Style) {
    this.mat.wireframe = s === 'wire'
    this.mat.transparent = s === 'clear'
    this.mat.opacity = s === 'clear' ? 0.35 : 1
    this.mat.needsUpdate = true
    this.touch()
  }
  section(on: boolean) {
    this.mat.clippingPlanes = on ? [this.clip] : []
    this.mat.side = on ? THREE.FrontSide : THREE.DoubleSide
    ;(this.cut.material as THREE.Material).clippingPlanes = [this.clip]
    this.cut.visible = on
    this.mat.needsUpdate = true
    this.touch()
  }
  toggles(o: { center: boolean; dims: boolean; grid: boolean }) {
    this.center.visible = o.center
    this.dims.visible = o.dims
    this.grid.visible = this.axes.visible = o.grid
    this.touch()
  }
  private geometry(d: MeshData) {
    const g = new THREE.BufferGeometry()
    g.setAttribute('position', new THREE.BufferAttribute(floats(d.positions), 3))
    g.setIndex(new THREE.BufferAttribute(indices(d.indices), 1))
    g.computeVertexNormals()
    return g
  }
  setDesign(d: MeshData, line: Float32Array, starts: number, od: number, length: number) {
    this.spring.geometry.dispose()
    this.cut.geometry = this.spring.geometry = this.geometry(d)
    const n = line.length / 3 / starts, seg: number[] = []
    for (let s = 0; s < starts; s++) for (let i = s * n; i < (s + 1) * n - 1; i++) seg.push(...line.subarray(i * 3, i * 3 + 6))
    this.center.geometry.dispose()
    this.center.geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(seg, 3))
    const first = this.bounds.max.z
    this.bounds.set(new THREE.Vector3(-od / 2, -od / 2, 0), new THREE.Vector3(od / 2, od / 2, length))
    // Dimension lines; the numbers are HTML labels placed by `project`.
    this.dims.clear()
    const r = od / 2 + 5
    const p = [r, 0, 0, r, 0, length, r - 2, 0, 0, r + 2, 0, 0, r - 2, 0, length, r + 2, 0, length,
      -od / 2, 0, length + 5, od / 2, 0, length + 5, -od / 2, 0, length + 3, -od / 2, 0, length + 7, od / 2, 0, length + 3, od / 2, 0, length + 7]
    this.dims.add(new THREE.LineSegments(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(p, 3)),
      new THREE.LineBasicMaterial({ color: 0x8b959e })))
    if (Math.abs(first - length) > 0.35 * first) this.view('iso')
    this.touch()
  }
  /** Loaded shape; the free shape stays visible as a ghost. */
  setLoaded(d: MeshData | null, free: MeshData | null) {
    this.ghost.visible = !!d
    if (d && free) {
      this.ghost.geometry.dispose()
      this.ghost.geometry = this.geometry(free)
    }
    const g = d ?? free
    if (g) {
      this.spring.geometry.dispose()
      this.cut.geometry = this.spring.geometry = this.geometry(g)
    }
    this.touch()
  }
  project(x: number, y: number, z: number): [number, number] {
    this.cam.updateMatrixWorld()
    const v = new THREE.Vector3(x, y, z).project(this.cam)
    const p = this.el.parentElement!
    return [((v.x + 1) / 2) * p.clientWidth, ((1 - v.y) / 2) * p.clientHeight]
  }
  /** Called after every new picture. */
  onMove(f: () => void) {
    this.after.add(f)
    return () => { this.after.delete(f) }
  }
  png(): string {
    this.r.render(this.scene, this.cam)
    return this.el.toDataURL('image/png').split(',')[1]
  }

  // ---------------------------------------------------------------- simulation
  mode(sim: boolean) {
    if (this.sim.visible === sim) return
    this.sim.visible = sim
    this.design.visible = !sim
    this.view('iso')
  }
  setMachine(m: Machine) {
    this.machine = m
    this.carriage.clear()
    this.tilt.clear()
    this.carriage.add(this.tilt)
    for (const o of [...this.table.children]) if (o !== this.beads) this.table.remove(o)
    const deck = new THREE.Mesh(new THREE.CylinderGeometry(m.table.radius, m.table.radius, 3, 96), new THREE.MeshStandardMaterial({ color: 0x5b646c, roughness: 0.8 }))
    deck.rotation.x = Math.PI / 2
    deck.position.z = -1.5
    const mark = new THREE.Mesh(new THREE.BoxGeometry(14, 3, 1), new THREE.MeshBasicMaterial({ color: 0x1fb6aa }))
    mark.position.set(m.table.radius - 9, 0, 0.1)
    this.table.add(deck, mark)
    for (const h of m.head) {
      const lo = [...h.min], hi = [...h.max]
      if (h.x_world) { lo[0] = h.x_world[0]; hi[0] = h.x_world[1] }
      const s = [0, 1, 2].map((i) => hi[i] - lo[i])
      const g = h.cylinder ? new THREE.CylinderGeometry(s[0] / 2, s[0] / 2, s[1], 32) : new THREE.BoxGeometry(s[0], s[1], s[2])
      const o = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ color: h.tilt ? 0x7f9db5 : 0x6b7075, transparent: true, opacity: h.x_world ? 0.12 : 0.45, depthWrite: false }))
      o.position.set((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2)
      if (h.x_world) o.userData.world = o.position.x
      ;(h.tilt ? this.tilt : this.carriage).add(o)
    }
    const nozzle = new THREE.Mesh(new THREE.ConeGeometry(3, 3, 24), new THREE.MeshStandardMaterial({ color: 0xd0a24a, metalness: 0.5, roughness: 0.4 }))
    nozzle.rotation.x = -Math.PI / 2
    nozzle.position.z = -m.arm_z + 1.5
    this.tilt.add(nozzle)
    this.touch()
  }
  setSim(d: SimData | null) {
    this.data = d
    if (this.beads) {
      this.table.remove(this.beads)
      this.beads.geometry.dispose()
      this.beads = null
    }
    if (!d || !this.machine) return
    const m = this.machine, sgn = m.table.c_sign
    const v: number[] = [], own: number[] = []
    let p = { ...d.start }
    // Every bead is a small box between two tip positions, in table coordinates.
    const tip = (j: { x: number; y: number; z: number; b: number; c: number }) => {
      const b = (j.b * Math.PI) / 180, c = (-sgn * j.c * Math.PI) / 180
      const x = j.x + m.arm_z * Math.sin(b) - m.table.centre[0], y = j.y - m.table.centre[1]
      const nx = -Math.sin(b), nz = Math.cos(b)
      return { p: [x * Math.cos(c) - y * Math.sin(c), x * Math.sin(c) + y * Math.cos(c), j.z + m.arm_z * (1 - Math.cos(b)) - m.table.top_z], n: [nx * Math.cos(c), nx * Math.sin(c), nz] }
    }
    const lerp = (a: typeof p, b: typeof p, f: number) => ({ x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f, z: a.z + (b.z - a.z) * f, b: a.b + (b.b - a.b) * f, c: a.c + (b.c - a.c) * f })
    for (let i = 0; i < d.count; i++) {
      const q = { x: d.x[i], y: d.y[i], z: d.z[i], b: d.b[i], c: d.c[i] }
      const k = d.kind[i]
      if (k >= 2 && k <= 5) {
        const n = Math.max(1, Math.ceil(Math.abs(q.c - p.c) / 12))
        let a = tip(p)
        for (let s = 1; s <= n; s++) {
          const b = tip(lerp(p, q, s / n))
          ribbon(v, a.p, b.p, b.n, d.w[i], d.h[i])
          own.push(i)
          a = b
        }
      }
      p = q
    }
    const g = new THREE.BufferGeometry()
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(v), 3))
    g.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(v.length), 3, true))
    g.computeVertexNormals()
    this.owner = Uint32Array.from(own)
    this.beads = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.7, side: THREE.DoubleSide }))
    this.table.add(this.beads)
    this.touch()
  }
  /** Colour beads by one quantity. Returns the value range for the legend. */
  paint(by: ColorBy): [number, number] | null {
    const d = this.data
    if (!d || !this.beads) return null
    const val = (i: number) => (by === 'tilt' ? Math.abs(d.b[i]) : by === 'time' ? d.t1[i] / 60 : by === 'kind' ? 0 : d[by][i])
    let lo = Infinity, hi = -Infinity
    for (const i of this.owner) { const x = val(i); if (x < lo) lo = x; if (x > hi) hi = x }
    const a = this.beads.geometry.getAttribute('color') as THREE.BufferAttribute
    const arr = a.array as Uint8Array, c = new THREE.Color()
    this.owner.forEach((i, n) => {
      if (by === 'kind') c.set(KIND_COLOR[d.kind[i]] ?? 0x7d858c)
      else c.lerpColors(LOW, HIGH, hi > lo ? (val(i) - lo) / (hi - lo) : 0.5)
      for (let k = 0; k < VERTS; k++) arr.set([c.r * 255, c.g * 255, c.b * 255], (n * VERTS + k) * 3)
    })
    a.needsUpdate = true
    this.touch()
    return by === 'kind' ? null : [lo, hi]
  }
  /** Show the machine at time `t`; returns the move index. */
  seek(t: number): { i: number; j: { x: number; y: number; z: number; b: number; c: number } } | null {
    const d = this.data, m = this.machine
    if (!d || !m || !d.count) return null
    let lo = 0, hi = d.count - 1
    while (lo < hi) { const k = (lo + hi) >> 1; if (d.t1[k] < t) lo = k + 1; else hi = k }
    const i = lo, f = Math.min(1, Math.max(0, (t - d.t0[i]) / Math.max(1e-9, d.t1[i] - d.t0[i])))
    const a = i ? { x: d.x[i - 1], y: d.y[i - 1], z: d.z[i - 1], b: d.b[i - 1], c: d.c[i - 1] } : d.start
    const mix = (k: 'x' | 'y' | 'z' | 'b' | 'c') => a[k] + (d[k][i] - a[k]) * f
    const j = { x: mix('x'), y: mix('y'), z: mix('z'), b: mix('b'), c: mix('c') }
    this.table.rotation.z = (m.table.c_sign * j.c * Math.PI) / 180
    this.carriage.position.set(j.x - m.table.centre[0], j.y - m.table.centre[1], j.z + m.arm_z - m.table.top_z)
    for (const o of this.carriage.children) if (o.userData.world !== undefined) o.position.x = o.userData.world - j.x
    this.tilt.rotation.y = (-j.b * Math.PI) / 180
    // Reveal beads up to this move.
    let l = 0, h = this.owner.length
    while (l < h) { const k = (l + h) >> 1; if (this.owner[k] < i) l = k + 1; else h = k }
    let e = l
    while (e < this.owner.length && this.owner[e] === i) e++
    this.beads?.geometry.setDrawRange(0, (l + Math.round((e - l) * f)) * VERTS)
    if (this.follow) {
      const b = (j.b * Math.PI) / 180
      const to = new THREE.Vector3(j.x + m.arm_z * Math.sin(b) - m.table.centre[0], j.y - m.table.centre[1], j.z + m.arm_z * (1 - Math.cos(b)) - m.table.top_z)
      this.cam.position.add(to.clone().sub(this.ctl.target))
      this.ctl.target.copy(to)
      this.ctl.update()
    }
    this.touch()
    return { i, j }
  }
}

const VERTS = 18
/** Three visible faces of a bead: top and both sides (18 vertices). */
function ribbon(v: number[], a: number[], b: number[], n: number[], w: number, h: number) {
  const d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
  let s = [d[1] * n[2] - d[2] * n[1], d[2] * n[0] - d[0] * n[2], d[0] * n[1] - d[1] * n[0]]
  const l = Math.hypot(s[0], s[1], s[2]) || 1
  s = s.map((x) => (x / l) * (w / 2))
  const at = (p: number[], side: number, down: number) => [0, 1, 2].map((i) => p[i] + s[i] * side - n[i] * h * down)
  const quad = (p: number[], q: number[], r: number[], t: number[]) => v.push(...p, ...q, ...r, ...p, ...r, ...t)
  quad(at(a, -0.85, 0), at(a, 0.85, 0), at(b, 0.85, 0), at(b, -0.85, 0))
  quad(at(a, 0.85, 0), at(a, 1, 1), at(b, 1, 1), at(b, 0.85, 0))
  quad(at(a, -1, 1), at(a, -0.85, 0), at(b, -0.85, 0), at(b, -1, 1))
}
