// Types of the helix-core API and the bridge to it.
import { invoke, isTauri } from '@tauri-apps/api/core'

export type Family = 'cylindrical' | 'conical' | 'barrel' | 'hourglass' | 'beehive' | 'custom_profile'
export type EndStyle = 'open' | 'open_ground' | 'closed' | 'closed_ground'
export interface End { style: EndStyle; closed_turns: number; transition_turns: number }
export type Section = { shape: string; corner_radius?: number; points?: number[][]; width: number; thickness: number; rotation_deg: number }
export type Pitch = { mode: 'constant' } | { mode: 'dual_rate'; ratio: number; split: number } | { mode: 'progressive'; ratio: number } | { mode: 'custom'; points: number[][] }
export interface Spec {
  family: Family; outer_diameter: number; top_diameter: number; mid_diameter: number; beehive_straight: number; diameter_points: number[][]
  section: Section; free_length: number; total_coils: number; left_handed: boolean; starts: number; start_angle_deg: number
  pitch: Pitch; bottom: End; top: End; closed_gap: number
}
export interface Prop { value: number; spread?: number | null; source: string }
export interface Material { id: string; name: string; manufacturer: string; notes: string; [k: string]: Prop | string | null | undefined }
export type Settings = Record<string, number | string>
export interface Check { id: string; title: string; how: string; done: boolean; evidence: string }
export interface HeadPart { name: string; tilt: boolean; min: number[]; max: number[]; cylinder: boolean; x_world?: number[] | null }
export interface Machine {
  id: string; name: string; firmware: string; source: string; x: number[]; y: number[]; z: number[]; b: number[]
  arm_x: number; arm_z: number; b_side: number; table: { centre: number[]; top_z: number; radius: number; c_sign: number; continuous: boolean }
  motion: Record<string, number>; extruder: Record<string, number>; home: number[]; head: HeadPart[]; checks: Check[]
}
export interface Test {
  id: string; label: string; date: string; material_id: string; spec: Spec; printed_j: number; tau_per_torque: number
  points: number[][]; set_after_unloading: number | null; cycles: number | null; temperature_c: number | null; notes: string
}
export interface Project {
  format: string; version: number; app_version: string; name: string; spec: Spec; material: Material; working_load: number
  settings: Settings; machine: Machine; tests: Test[]; active_test: string | null
}
export type Basis = 'theoretical' | 'calibrated' | 'estimate' | 'unsupported'
export interface Value { key: string; label: string; value: number | null; low: number | null; high: number | null; unit: string; basis: Basis; note: string }
export interface CurvePoint { displacement: number; force: number; rate: number; stress: number; closed_turns: number }
export interface Issue { severity: 'info' | 'warning' | 'critical'; code: string; message: string; line: number | null }
export interface Mechanics { values: Value[]; curve: CurvePoint[]; curve_basis: Basis; issues: Issue[] }
export interface MeshData { positions: string; indices: string }
export interface Design {
  mesh: MeshData; centerline: string; starts: number; mechanics: Mechanics; issues: Issue[]; watertight: boolean
  section: number[][]; printed_section: number[][] | null; min_gap: number | null
}
export interface Strategy { id: string; name: string; verdict: 'recommended' | 'possible' | 'rejected'; native: boolean; reasons: string[] }
export interface Stats {
  seconds: number; mandrel_seconds: number; wind_seconds: number; spring_filament_mm: number; mandrel_filament_mm: number; spring_grams: number | null
  table_turns: number; peak_table_speed: number; peak_table_accel: number; peak_flow: number; mean_wind_speed: number; passes: number
  gcode_lines: number; commands_per_second: number
}
export interface Manufacture {
  error?: string; strategies: Strategy[]; stats?: Stats; issues?: Issue[]; exportable?: boolean; machine_ready?: boolean
  path?: { moves: number; max_position_error: number; max_midpoint_error: number; max_direction_error_deg: number; extrusion_error_percent: number; ok: boolean }
  collision?: { poses: number; collisions: number; min_clearance: number; min_clearance_part: string; min_support: number; unsupported_mm: number; longest_unsupported_mm: number }
  beads?: { layers: { n0: number; n1: number; a0: number; a1: number; beads: number; bead_width: number }[]; passes: number; ideal_area: number; printed_area: number }
  mandrel?: { profile: number[][]; base: number; height: number; removal: string; slides_off: boolean }
  mechanics?: Mechanics
}
export type Scope = 'full' | 'mandrel_only' | 'dry_run'
export interface Needs { force: number; deflection: number; tolerance: number; max_outer: number; min_inner: number; free_length: number; max_solid: number; safety: number }
export interface Solution {
  candidates: { spec: Spec; force: number; safety: number | null; solid: number; mass: number | null; passes: number; winding_minutes: number; score: number }[]
  tried: number; reasons: [string, number][]
}
export interface Fit { g: number; g_low: number; g_high: number; rms_percent: number; points: number[][]; max_stress: number; max_displacement: number }

export const desktop = isTauri()

export async function call<T>(cmd: string, args: object = {}): Promise<T> {
  if (desktop) return invoke<T>('call', { cmd, args })
  const r = await fetch('/api/' + cmd, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args) })
    .catch(() => { throw 'The HelixForge core is not running (helixforge-cli serve).' })
  const j = await r.json().catch(() => { throw 'The HelixForge core is not running (helixforge-cli serve).' })
  if (j.error !== undefined) throw j.error
  return j.ok
}

const bytes = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0)).buffer
export const floats = (s: string) => new Float32Array(bytes(s))
export const indices = (s: string) => new Uint32Array(bytes(s))

// ---- files: native dialogs in the app, plain browser upload/download in development
export async function openText(ext: string): Promise<{ path: string; text: string } | null> {
  if (desktop) {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const path = await open({ multiple: false, filters: [{ name: ext, extensions: [ext] }] })
    return path ? { path, text: await invoke<string>('read_text', { path }) } : null
  }
  return new Promise((done) => {
    const i = document.createElement('input')
    i.type = 'file'
    i.accept = '.' + ext
    i.onchange = async () => done(i.files?.[0] ? { path: i.files[0].name, text: await i.files[0].text() } : null)
    i.oncancel = () => done(null)
    i.click()
  })
}
export async function saveProject(text: string, name: string, path: string | null): Promise<string | null> {
  if (desktop) {
    const { save } = await import('@tauri-apps/plugin-dialog')
    const p = path ?? (await save({ defaultPath: name + '.hforge', filters: [{ name: 'HelixForge project', extensions: ['hforge'] }] }))
    if (p) await invoke('write_project', { path: p, text })
    return p
  }
  const a = document.createElement('a')
  a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }))
  a.download = name + '.hforge'
  a.click()
  URL.revokeObjectURL(a.href)
  return a.download
}
export async function pickFolder(): Promise<string | null> {
  if (!desktop) return null
  const { open } = await import('@tauri-apps/plugin-dialog')
  return open({ directory: true })
}
export const defaultFolder = () => (desktop ? invoke<string>('default_folder') : Promise.resolve(''))
