import { useState } from 'react'
import { call, openText, type Machine, type Manufacture, type Project, type Settings } from './core'
import { Group, Num, Pick } from './bits'
import { show, time, type Units } from './units'

type Ctx = { project: Project; units: Units; edit: (f: (p: Project) => void) => void; fail: (e: unknown) => void }

export function SettingsPanel(p: Ctx & { defaults: Settings }) {
  const s = p.project.settings
  const N = (k: string, label: string, help: string, unit = '', step = 1) => <Num key={k} label={label} help={help} value={s[k] as number} unit={unit} step={step} units={p.units} onChange={(v) => p.edit((q) => { q.settings[k] = v })} />
  const presets: Record<string, Settings> = JSON.parse(localStorage.hfPresets ?? '{}')
  const [, redraw] = useState(0)
  const store = (x: Record<string, Settings>) => { localStorage.hfPresets = JSON.stringify(x); redraw((n) => n + 1) }
  const [name, setName] = useState('')
  return <>
    <Group title="Preset" open>
      <Pick label="Load" help="Replaces all winding settings below." value="" options={[['', 'Choose…'], ['*', 'Standard'], ...Object.keys(presets).map((k) => [k, k] as [string, string])]} onChange={(k) => k && p.edit((q) => { q.settings = structuredClone(k === '*' ? p.defaults : { ...p.defaults, ...presets[k] }) })} />
      <div className="row"><input style={{ flex: 1 }} aria-label="Preset name" placeholder="Preset name" value={name} onChange={(e) => setName(e.target.value)} />
        <button disabled={!name.trim() || name === '*'} onClick={() => { store({ ...presets, [name.trim()]: s }); setName('') }}>Save</button></div>
    </Group>
    <Group title="Spring beads" open>
      {N('bead_width', 'Bead width', 'Width of one extruded line. 1 to 1.2 times the nozzle works well.', 'mm', 0.05)}
      {N('bead_height', 'Bead height', 'Thickness of one winding layer. Thinner follows round wire better but takes longer.', 'mm', 0.05)}
      {N('wind_speed', 'Winding speed', 'Speed of the nozzle over the spring.', 'mm/s')}
      {N('flow', 'Flow multiplier', 'Same meaning as in your slicer.', '', 0.01)}
      {N('nozzle_temp', 'Nozzle temperature', '0 = use the value of the material.', '°C', 5)}
      {N('fan_percent', 'Fan', 'Part cooling while winding.', '%', 5)}
      {N('max_flow', 'Largest flow', 'Plastic the hotend can melt per second.', 'mm³/s', 0.5)}
    </Group>
    <Group title="Mandrel" open>
      <Pick label="Mandrel" help="The core the spring is wound on. Printed: made first in the same job. Existing: your own rod or an earlier print, fixed exactly in the centre of the table." value={s.mandrel_mode as string} options={[['print', 'Print it first'], ['existing', 'Already on table']]} onChange={(v) => p.edit((q) => { q.settings.mandrel_mode = v })} />
      <Pick label="Release" help="What keeps the spring from welding to the mandrel. The job pauses so that you can swap filament or put on tape." value={s.release as string} options={[['filament_swap', 'Other filament'], ['tape', 'Tape'], ['none', 'Nothing']]} onChange={(v) => p.edit((q) => { q.settings.release = v })} />
      {N('mandrel_temp', 'Temperature', 'Nozzle temperature for the mandrel.', '°C', 5)}
      {N('mandrel_speed', 'Speed', 'Speed of the nozzle on the mandrel wall.', 'mm/s')}
      {N('mandrel_walls', 'Walls', 'Number of lines in the mandrel wall.')}
      {N('mandrel_layer', 'Layer height', 'Layer height of the mandrel.', 'mm', 0.05)}
      {N('brim_width', 'Brim', 'Flat ring that holds the mandrel to the table.', 'mm')}
      {N('mandrel_offset', 'Radius correction', 'Added to the mandrel radius: minus the tape thickness, or a correction after measuring a printed mandrel.', 'mm', 0.05)}
      {N('pause_minutes', 'Pause limit', 'How long the printer waits at the pause before its idle timeout.', 'min', 10)}
    </Group>
    <Group title="Motion and limits">
      {N('travel_speed', 'Travel speed', 'Speed without extruding.', 'mm/s', 5)}
      {N('wind_tilt', 'Head tilt', 'Tilt while winding. 90 would lay the nozzle flat; a little less keeps the gantry higher.', 'deg')}
      {N('lead_angle', 'Lead angle', 'Turns the contact point around the spring, so that the nozzle leans along the path.', 'deg')}
      {N('max_off_normal', 'Off-square limit', 'Largest angle between nozzle and surface before the job is refused.', 'deg')}
      {N('max_overhang', 'Overhang limit', 'How far one winding layer may stick out over the one below.', 'deg', 5)}
      {N('segment_deg', 'Segment', 'Table angle per G-code line. Smaller is finer and gives a longer file.', 'deg', 0.5)}
      {N('clearance', 'Safety distance', 'Smallest allowed gap between the head and the part.', 'mm', 0.1)}
    </Group>
  </>
}

function Beads({ m }: { m: Manufacture }) {
  const l = m.beads!.layers, n0 = Math.min(...l.map((x) => x.n0)), n1 = Math.max(...l.map((x) => x.n1)), a = Math.max(...l.map((x) => Math.max(-x.a0, x.a1)))
  const k = 170 / Math.max(n1 - n0, 2 * a)
  return (
    <svg viewBox={`-4 -4 ${(n1 - n0) * k + 8} ${2 * a * k + 8}`} style={{ width: (n1 - n0) * k + 8, maxWidth: '100%' }} role="img" aria-label="Beads across the wire">
      {l.flatMap((x, i) => Array.from({ length: x.beads }, (_, j) => <rect key={i + '.' + j} x={(x.n0 - n0) * k} y={(a - x.a0 - (j + 1) * x.bead_width) * k} width={(x.n1 - x.n0) * k} height={x.bead_width * k} rx={Math.min(x.n1 - x.n0, x.bead_width) * k * 0.35} fill="var(--series)" stroke="var(--bg)" strokeWidth={1.5} />))}
    </svg>
  )
}

export function MachineChecks(p: Ctx) {
  const m: Machine = p.project.machine, left = m.checks.filter((c) => !c.done).length
  const [diff, setDiff] = useState<[string, number, number | null][] | null>(null)
  const compare = async () => {
    try { const f = await openText('cfg'); if (f) setDiff(await call('compare_config', { project: p.project, text: f.text })) } catch (e) { p.fail(e) }
  }
  return (
    <section>
      <div className="head"><h2>Before G-code counts as machine-ready: {left ? `${left} of ${m.checks.length} checks open` : 'all checks done'}</h2><button onClick={compare}>Compare with printer.cfg…</button></div>
      {diff && <p className="note">{diff.length ? 'Different from the profile: ' + diff.map(([k, v, c]) => `${k} is ${c ?? 'missing'}, profile says ${v}`).join('; ') : 'The profile matches that configuration.'}</p>}
      <table><tbody>{m.checks.map((c, i) => (
        <tr key={c.id}>
          <td style={{ width: 26 }}><input type="checkbox" aria-label={c.title} checked={c.done} disabled={!c.done && !c.evidence.trim()} title={c.evidence.trim() ? '' : 'First write down what you measured or saw'} onChange={(e) => p.edit((q) => { q.machine.checks[i].done = e.target.checked })} /></td>
          <td><b>{c.title}</b><small>{c.how}</small></td>
          <td style={{ width: '32%' }}><input style={{ width: '100%' }} aria-label={'Result: ' + c.title} placeholder="What you measured or saw" key={c.evidence} defaultValue={c.evidence} onBlur={(e) => e.target.value !== c.evidence && p.edit((q) => { q.machine.checks[i].evidence = e.target.value; if (!e.target.value.trim()) q.machine.checks[i].done = false })} /></td>
        </tr>
      ))}</tbody></table>
    </section>
  )
}

/** Projects carry their own machine profile. Tell the user when the printer has been re-measured since. */
function ProfileAge(p: Ctx & { current: Machine }) {
  const bare = (m: Machine) => JSON.stringify({ ...m, checks: m.checks.map((c) => c.id), source: '' })
  if (p.project.machine.id !== p.current.id || bare(p.project.machine) === bare(p.current)) return null
  return <div className="banner"><b>Older machine profile.</b> This project was saved with other printer measurements than the ones in this version of HelixForge. <button className="link" onClick={() => p.edit((q) => {
    const old = q.machine.checks
    q.machine = structuredClone(p.current)
    for (const c of q.machine.checks) { const o = old.find((x) => x.id === c.id); if (o?.done) Object.assign(c, { done: true, evidence: o.evidence }) }
  })}>Use the current profile</button></div>
}

export function ManufacturePage(p: Ctx & { m: Manufacture | null; busy: boolean; current: Machine }) {
  const { m, units: u } = p, s = m?.stats, c = m?.collision
  if (!m) return <div className="page"><p className="note">{p.busy ? 'Planning and checking the winding job…' : 'Fix the design errors first.'}</p></div>
  return (
    <div className="page">
      <ProfileAge {...p} />
      {m.error ? <div className="banner bad"><b>No winding job.</b> {m.error}</div>
        : !m.exportable ? <div className="banner bad"><b>G-code is blocked.</b> Fix the errors on the right. The 3D files can still be exported.</div>
        : !m.machine_ready ? <div className="banner"><b>Draft only.</b> The job passes every calculated check, but the machine checks below are not finished. It has not run on the printer.</div> : null}
      <div className="two">
        <section><h2>Ways to make this spring</h2>{m.strategies.map((x) => (
          <div key={x.id} style={{ marginTop: 8 }}><b>{x.name}</b> <span className={'verdict v-' + x.verdict}>{{ recommended: '✓ Recommended', possible: 'Possible, outside HelixForge', rejected: '✕ Not suitable' }[x.verdict]}</span><ul>{x.reasons.map((r) => <li key={r}>{r}</li>)}</ul></div>
        ))}</section>
        {s && c && m.beads && m.mandrel && <section>
          <h2>Winding job</h2>
          <table><tbody>
            <tr><td>Motion time</td><td className="r">{time(s.seconds)}<small>mandrel {time(s.mandrel_seconds)}, winding {time(s.wind_seconds)}; heating and the pause come on top</small></td></tr>
            <tr><td>Filament</td><td className="r">{(s.spring_filament_mm / 1000).toFixed(2)} m spring<small>{(s.mandrel_filament_mm / 1000).toFixed(2)} m mandrel</small></td></tr>
            <tr><td>Beads</td><td className="r">{m.beads.passes} passes in {m.beads.layers.length} layers</td></tr>
            <tr><td>Fastest table</td><td className="r">{s.peak_table_speed.toFixed(0)}°/s, {s.table_turns.toFixed(0)} turns in total</td></tr>
            <tr><td>Largest flow</td><td className="r">{s.peak_flow.toFixed(1)} mm³/s</td></tr>
            <tr><td>Closest approach</td><td className="r">{show(c.min_clearance, 'mm', u)}<small>{c.min_clearance_part}; {c.collisions} collisions in {c.poses.toLocaleString('en')} positions</small></td></tr>
            <tr><td>Read-back check</td><td className="r">{m.path!.ok ? '✓ matches the plan' : '✕ does not match'}<small>{m.path!.moves.toLocaleString('en')} moves, {(m.path!.max_position_error * 1000).toFixed(2)} µm largest error</small></td></tr>
            <tr><td>Mandrel</td><td className="r">{show(m.mandrel.height, 'mm', u)} high<small>{m.mandrel.removal}</small></td></tr>
          </tbody></table>
          <div style={{ marginTop: 12 }}><h2>Beads across the wire</h2><Beads m={m} /><p className="note">Mandrel side on the left. Printed area {show(m.beads.printed_area, '', 'metric')} mm², design {show(m.beads.ideal_area, '', 'metric')} mm².</p></div>
        </section>}
      </div>
      <MachineChecks {...p} />
    </div>
  )
}
