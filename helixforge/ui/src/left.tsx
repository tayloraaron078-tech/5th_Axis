import { useState } from 'react'
import { call, type End, type EndStyle, type Family, type Material, type Pitch, type Project, type Section, type Spec } from './core'
import { Group, Num, Pick } from './bits'
import type { Units } from './units'

const FAMILIES: [Family, string, boolean][] = [['cylindrical', 'Cylinder', true], ['conical', 'Cone', true], ['beehive', 'Beehive', true], ['barrel', 'Barrel', false], ['hourglass', 'Hourglass', false], ['custom_profile', 'Custom', false]]
const WIDTHS: Record<Family, number[]> = { cylindrical: [16, 16, 16, 16, 16], conical: [9, 11, 13, 15, 17], beehive: [9, 14, 16, 16, 16], barrel: [11, 15, 17, 15, 11], hourglass: [17, 13, 11, 13, 17], custom_profile: [12, 17, 13, 16, 10] }
const Icon = ({ f }: { f: Family }) => (
  <svg viewBox="0 0 44 46" aria-hidden>{WIDTHS[f].map((w, i) => <path key={i} d={`M${22 - w} ${11 + i * 7.5} L${22 + w} ${5 + i * 7.5}`} />)}</svg>
)
const ENDS: [EndStyle, string][] = [['closed_ground', 'Closed, flat'], ['closed', 'Closed'], ['open_ground', 'Open, flat'], ['open', 'Open']]
const SHAPES: [string, string][] = [['circle', 'Round'], ['ellipse', 'Oval'], ['rectangle', 'Rectangle'], ['triangle', 'Triangle'], ['hexagon', 'Hexagon'], ['d_shape', 'D-shape'], ['polygon', 'Custom points']]

/** "x y" per line. */
function Points(p: { label: string; help: string; value: number[][]; onChange: (v: number[][]) => void }) {
  const show = p.value.map((q) => q.join(' ')).join('\n')
  const [t, setT] = useState<string | null>(null)
  const [bad, setBad] = useState('')
  return (
    <label className="note" title={p.help}>{p.label}
      <textarea rows={5} style={{ width: '100%', display: 'block', fontFamily: 'Consolas, monospace' }} value={t ?? show} onChange={(e) => setT(e.target.value)}
        onBlur={() => {
          if (t === null) return
          const v = t.trim().split('\n').map((l) => l.trim().split(/[\s,;]+/).map(Number))
          if (v.length < 2 || v.some((q) => q.length !== 2 || q.some((n) => !Number.isFinite(n)))) return setBad('Write two numbers on every line.')
          setBad('')
          setT(null)
          p.onChange(v)
        }} />
      {bad && <span style={{ color: 'var(--bad)' }}>{bad}</span>}
    </label>
  )
}

export function DesignPanel(p: { project: Project; units: Units; pitch: number | null; materials: Material[]; edit: (f: (p: Project) => void) => void; fail: (e: unknown) => void }) {
  const s = p.project.spec, u = p.units
  const [adv, setAdv] = useState(localStorage.hfMode === 'advanced')
  const [idMoves, setIdMoves] = useState<'od' | 'wire'>('od')
  const [pitchMoves, setPitchMoves] = useState<'length' | 'coils'>('length')
  const set = (f: (s: Spec) => void) => p.edit((q) => f(q.spec))
  const wire = s.section.thickness, round = s.section.shape === 'circle'
  const setSection = (f: (c: Section) => void) => set((q) => { f(q.section); if (q.section.shape === 'circle') q.section.thickness = q.section.width })
  const end = (side: 'top' | 'bottom', name: string) => {
    const e: End = s[side]
    return (
      <Group title={name} open={!adv}>
        <Pick label="Style" help="Closed: the last coil lies flat against its neighbour. Flat: the end is cut level so the spring stands straight." value={e.style} options={ENDS} onChange={(v) => set((q) => { q[side].style = v })} />
        {adv && e.style.startsWith('closed') && <>
          <Num label="Closed coils" help="How many coils at this end lie against each other and do not spring." value={e.closed_turns} step={0.25} min={0} max={5} units={u} onChange={(v) => set((q) => { q[side].closed_turns = v })} />
          <Num label="Transition" help="Turns used to go smoothly from the closed coils to the normal spacing." value={e.transition_turns} step={0.1} min={0.1} max={3} units={u} onChange={(v) => set((q) => { q[side].transition_turns = v })} />
        </>}
      </Group>
    )
  }
  const setPitch = async (v: number) => {
    try {
      const r = await call<number>('solve_length', { project: p.project, pitch: v, solve: pitchMoves })
      set((q) => { if (pitchMoves === 'length') q.free_length = +r.toFixed(4); else q.total_coils = +r.toFixed(4) })
    } catch (e) { p.fail(e) }
  }
  return <>
    <section className="box">
      <div className="seg" role="group" aria-label="Level of detail">
        {[false, true].map((a) => <button key={String(a)} className={a === adv ? 'on' : ''} aria-pressed={a === adv} onClick={() => { setAdv(a); localStorage.hfMode = a ? 'advanced' : 'simple' }}>{a ? 'Advanced' : 'Simple'}</button>)}
      </div>
      <div className="gallery">
        {FAMILIES.map(([f, n, wind]) => (
          <button key={f} className={s.family === f ? 'on' : ''} aria-pressed={s.family === f} title={wind ? 'Can be wound on the 5-axis printer' : '3D model always; winding depends on the shape'} onClick={() => set((q) => { q.family = f })}>
            <Icon f={f} />{n}<small>{wind ? 'windable' : 'model'}</small>
          </button>
        ))}
      </div>
    </section>
    <Group title="Size" open>
      <Num label={s.family === 'cylindrical' ? 'Outside diameter' : 'Outside, bottom'} help="Across the outside of the coil." value={s.outer_diameter} unit="mm" min={3} max={250} units={u} onChange={(v) => set((q) => { q.outer_diameter = v })} />
      {(s.family === 'conical' || s.family === 'beehive') && <Num label="Outside, top" help="Outside diameter at the top end." value={s.top_diameter} unit="mm" min={3} max={250} units={u} onChange={(v) => set((q) => { q.top_diameter = v })} />}
      {(s.family === 'barrel' || s.family === 'hourglass') && <Num label="Outside, middle" help="Outside diameter half way up." value={s.mid_diameter} unit="mm" min={3} max={250} units={u} onChange={(v) => set((q) => { q.mid_diameter = v })} />}
      {s.family === 'beehive' && adv && <Num label="Straight part" help="Share of the height before the taper starts (0 to 0.95)." value={s.beehive_straight} step={0.05} min={0} max={0.95} units={u} onChange={(v) => set((q) => { q.beehive_straight = v })} />}
      {s.family === 'custom_profile' && <Points label="Height (0 to 1) and outside diameter in mm" help="One point per line, from bottom to top." value={s.diameter_points} onChange={(v) => set((q) => { q.diameter_points = v })} />}
      <Num label="Inside diameter" help="Space inside the coil, at the bottom. Changing it moves the dimension chosen below." value={s.outer_diameter - 2 * wire} unit="mm" min={0.5} max={250} units={u}
        onChange={(v) => set((q) => { if (idMoves === 'od') q.outer_diameter = v + 2 * wire; else { q.section.thickness = (q.outer_diameter - v) / 2; if (round) q.section.width = q.section.thickness } })} />
      <Pick label="… then change" help="Which dimension gives way when you edit the inside diameter. The other one stays locked." value={idMoves} options={[['od', 'Outside'], ['wire', 'Wire']]} onChange={setIdMoves} />
      {round && <Num label="Wire diameter" help="Thickness of the round spring wire." value={s.section.width} unit="mm" step={0.25} min={0.5} max={60} units={u} onChange={(v) => setSection((c) => { c.width = v })} />}
      <Num label="Free length" help="Height of the spring with no load." value={s.free_length} unit="mm" min={2} max={400} units={u} onChange={(v) => set((q) => { q.free_length = v })} />
      <Num label="Total coils" help="All coils, including the closed ones at the ends." value={s.total_coils} step={0.5} min={1} max={60} units={u} onChange={(v) => set((q) => { q.total_coils = v })} />
      {p.pitch !== null && <>
        <Num label="Pitch" help="Distance from one coil to the next in the working part. Changing it moves the dimension chosen below." value={+p.pitch.toFixed(4)} unit="mm" step={0.25} min={0.2} max={100} units={u} onChange={setPitch} />
        <Pick label="… then change" help="Which dimension gives way when you edit the pitch. The other one stays locked." value={pitchMoves} options={[['length', 'Free length'], ['coils', 'Coils']]} onChange={setPitchMoves} />
      </>}
      <Pick label="Winding" help="Right-hand springs turn like a normal screw thread." value={s.left_handed ? 'l' : 'r'} options={[['r', 'Right-hand'], ['l', 'Left-hand']]} onChange={(v) => set((q) => { q.left_handed = v === 'l' })} />
      {adv && <>
        <Pick label="Coil spacing" help="Uneven spacing makes the spring stiffer as it closes." value={s.pitch.mode} options={[['constant', 'Even'], ['dual_rate', 'Two rates'], ['progressive', 'Progressive'], ['custom', 'Custom points']]}
          onChange={(m) => set((q) => { q.pitch = ({ constant: { mode: 'constant' }, dual_rate: { mode: 'dual_rate', ratio: 2, split: 0.5 }, progressive: { mode: 'progressive', ratio: 2 }, custom: { mode: 'custom', points: [[0, 1], [0.5, 1.5], [1, 1]] } } as Record<string, Pitch>)[m] })} />
        {(s.pitch.mode === 'dual_rate' || s.pitch.mode === 'progressive') && <Num label="Spacing ratio" help="Widest spacing divided by the closest." value={s.pitch.ratio} step={0.1} min={0.2} max={5} units={u} onChange={(v) => set((q) => { (q.pitch as { ratio: number }).ratio = v })} />}
        {s.pitch.mode === 'dual_rate' && <Num label="Split" help="Share of the coils with the first spacing (0 to 1)." value={s.pitch.split} step={0.05} min={0.05} max={0.95} units={u} onChange={(v) => set((q) => { (q.pitch as { split: number }).split = v })} />}
        {s.pitch.mode === 'custom' && <Points label="Position (0 to 1) and relative spacing" help="One point per line, along the coils from bottom to top." value={s.pitch.points} onChange={(v) => set((q) => { (q.pitch as { points: number[][] }).points = v })} />}
        <Num label="Starts" help="Number of separate wires wound side by side." value={s.starts} min={1} max={8} units={u} onChange={(v) => set((q) => { q.starts = Math.round(v) })} />
        <Num label="Start angle" help="Direction in which the wire begins." value={s.start_angle_deg} unit="deg" step={15} min={-360} max={360} units={u} onChange={(v) => set((q) => { q.start_angle_deg = v })} />
        <Num label="Closed-coil gap" help="Free gap left between closed coils, so that they do not weld together while printing." value={s.closed_gap} unit="mm" step={0.05} min={0} max={5} units={u} onChange={(v) => set((q) => { q.closed_gap = v })} />
      </>}
    </Group>
    {end('bottom', 'Bottom end')}
    {end('top', 'Top end')}
    <Group title="Wire shape" open={adv}>
      <Pick label="Shape" help="Outline of the wire when cut across." value={s.section.shape} options={SHAPES as [string, string][]} onChange={(v) => setSection((c) => { c.shape = v; if (v === 'rectangle') c.corner_radius ??= 0.4; else delete c.corner_radius; if (v === 'polygon') c.points ??= [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]; else delete c.points })} />
      {!round && <>
        <Num label="Along the axis" help="Wire size measured along the length of the spring." value={s.section.width} unit="mm" step={0.25} min={0.5} max={60} units={u} onChange={(v) => setSection((c) => { c.width = v })} />
        <Num label="Across (radial)" help="Wire size measured from the inside to the outside of the coil." value={s.section.thickness} unit="mm" step={0.25} min={0.5} max={60} units={u} onChange={(v) => setSection((c) => { c.thickness = v })} />
        {adv && <Num label="Rotation" help="Turns the wire outline about its own centre." value={s.section.rotation_deg} unit="deg" step={5} min={-180} max={180} units={u} onChange={(v) => setSection((c) => { c.rotation_deg = v })} />}
      </>}
      {s.section.shape === 'rectangle' && <Num label="Corner radius" help="Rounds the corners of the wire." value={s.section.corner_radius ?? 0} unit="mm" step={0.1} min={0} max={30} units={u} onChange={(v) => setSection((c) => { c.corner_radius = v })} />}
      {s.section.shape === 'polygon' && <Points label="Outline points: outward, along the axis" help="At least three points, scaled to the sizes above." value={s.section.points ?? []} onChange={(v) => setSection((c) => { c.points = v })} />}
    </Group>
    <Group title="Material and load" open>
      <Pick label="Material" help="Values come from data sheets. Unknown values stay unknown." value={p.project.material.id} options={p.materials.some((m) => m.id === p.project.material.id) ? p.materials.map((m) => [m.id, m.name]) : [[p.project.material.id, p.project.material.name], ...p.materials.map((m) => [m.id, m.name] as [string, string])]}
        onChange={(id) => p.edit((q) => { const m = p.materials.find((x) => x.id === id); if (m) q.material = structuredClone(m) })} />
      <Num label="Working load" help="Force the spring carries in use. 0 = not given." value={p.project.working_load} unit="N" step={0.5} min={0} max={100000} units={u} onChange={(v) => p.edit((q) => { q.working_load = v })} />
      {p.project.material.notes && <p className="note">{p.project.material.notes as string}</p>}
    </Group>
  </>
}
