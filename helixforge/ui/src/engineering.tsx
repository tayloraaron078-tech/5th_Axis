import { useState } from 'react'
import { call, type Material, type Mechanics, type Needs, type Project, type Prop, type Solution } from './core'
import { Group, METRICS, Num, PerfChart, Values, type Metric } from './bits'
import { show, time, type Units } from './units'

type Ctx = { project: Project; units: Units; edit: (f: (p: Project) => void) => void; fail: (e: unknown) => void }

export function NeedsPanel(p: Ctx) {
  const [n, setN] = useState<Needs>({ force: 5, deflection: 15, tolerance: 5, max_outer: 34, min_inner: 12, free_length: 60, max_solid: 0, safety: 2 })
  const [r, setR] = useState<Solution | null>(null)
  const [busy, setBusy] = useState(false)
  const F = (k: keyof Needs, label: string, help: string, unit: string, step = 1) => <Num label={label} help={help} value={n[k]} unit={unit} step={step} min={0} max={100000} units={p.units} onChange={(v) => setN({ ...n, [k]: v })} />
  const go = async () => {
    setBusy(true)
    try { setR(await call<Solution>('solve', { project: p.project, needs: n })) } catch (e) { p.fail(e) } finally { setBusy(false) }
  }
  return <>
    <Group title="What the spring must do" open>
      {F('force', 'Force', 'Force wanted at the compression below.', 'N', 0.5)}
      {F('deflection', 'at compression', 'How far the spring is pushed when it gives that force.', 'mm')}
      {F('tolerance', 'Force tolerance', 'Accepted error of the calculated force.', '%')}
      {F('max_outer', 'Largest outside', 'The spring must fit inside this diameter.', 'mm')}
      {F('min_inner', 'Smallest inside', 'A rod of this diameter must fit through.', 'mm')}
      {F('free_length', 'Free length', 'Length with no load.', 'mm')}
      {F('max_solid', 'Longest when solid', 'Largest allowed length with all coils touching. 0 = no limit.', 'mm')}
      {F('safety', 'Safety factor', 'Strength divided by stress, for a single static load. 0 = do not check. It says nothing about repeated loads.', '', 0.5)}
      <button className="main" disabled={busy} onClick={go}>{busy ? 'Searching…' : 'Find springs'}</button>
      <p className="note">Uses round wire, the present material and the present end style.</p>
    </Group>
    {r && <section className="box">
      <h2>{r.candidates.length ? 'Best matches' : 'No spring meets all of this'}</h2>
      {r.candidates.map((c, i) => (
        <button key={i} style={{ textAlign: 'left' }} onClick={() => p.edit((q) => { q.spec = structuredClone(c.spec); q.working_load = +c.force.toFixed(3) })}>
          <b>Wire {show(c.spec.section.width, 'mm', p.units)}, outside {show(c.spec.outer_diameter, 'mm', p.units)}, {c.spec.total_coils.toFixed(1)} coils</b>
          <div className="note">{show(c.force, 'N', p.units)}, safety {c.safety?.toFixed(1) ?? 'unknown'}, winding about {time(c.winding_minutes * 60)}{c.mass !== null && `, ${show(c.mass, 'g', p.units)}`}</div>
        </button>
      ))}
      <p className="note">{r.tried} sizes tried. Limits that ruled designs out:</p>
      <ul className="note">{r.reasons.map(([t, k]) => <li key={t}>{t} ({k})</li>)}</ul>
    </section>}
  </>
}

const PROPS: [string, string, string][] = [
  ['density', 'Density', 'g/cm³'], ['youngs_xy', "Young's modulus along the bead", 'MPa'], ['youngs_z', "Young's modulus across layers", 'MPa'], ['poisson', "Poisson's ratio", ''],
  ['shear_modulus_measured', 'Shear modulus, measured', 'MPa'], ['tensile_xy', 'Tensile strength along the bead', 'MPa'], ['tensile_z', 'Tensile strength across layers', 'MPa'],
  ['shear_strength', 'Shear strength', 'MPa'], ['elongation_xy_pct', 'Elongation at break', '%'], ['heat_deflection_c', 'Heat deflection', '°C'], ['nozzle_temp', 'Nozzle temperature', '°C'], ['max_flow', 'Largest flow', 'mm³/s'],
]
function MaterialTable(p: Ctx) {
  const m: Material = p.project.material
  const put = (k: string, f: (x: Prop) => Prop | null) => p.edit((q) => { q.material[k] = f((q.material[k] as Prop) ?? { value: 0, spread: null, source: '' }) })
  return (
    <section>
      <div className="head"><h2>Material values: {m.name}</h2><span className="note">Kept in this project. Leave a value empty if you do not know it.</span></div>
      <table><thead><tr><th>Property</th><th className="r">Value</th><th>Unit</th><th>Source</th></tr></thead><tbody>
        {PROPS.map(([k, label, unit]) => {
          const v = m[k] as Prop | null | undefined
          return <tr key={k + m.id}>
            <td>{label}</td>
            <td className="r"><input aria-label={label} style={{ width: 90, textAlign: 'right' }} placeholder="unknown" key={String(v?.value)} defaultValue={v?.value ?? ''}
              onBlur={(e) => { const t = e.target.value.trim(), x = Number(t); if (t === '') { if (v) put(k, () => null) } else if (Number.isFinite(x) && x > 0) { if (x !== v?.value) put(k, () => ({ value: x, spread: null, source: 'Entered by you' })) } else e.target.value = String(v?.value ?? '') }} />{v?.spread ? <small>± {v.spread}</small> : null}</td>
            <td>{unit}</td>
            <td>{v ? <input aria-label={label + ' source'} style={{ width: '100%' }} key={v.source} defaultValue={v.source} onBlur={(e) => e.target.value !== v.source && put(k, (x) => ({ ...x, source: e.target.value }))} /> : <span className="note">unknown</span>}</td>
          </tr>
        })}
      </tbody></table>
    </section>
  )
}

export function EngineeringPage(p: Ctx & { mech: Mechanics | null }) {
  return (
    <div className="page">
      {p.mech && <>
        <div className="charts">{(Object.keys(METRICS) as Metric[]).map((k) => <PerfChart key={k} mech={p.mech!} metric={k} units={p.units} />)}</div>
        <section><h2>All calculated values</h2><Values list={p.mech.values} units={p.units} /></section>
      </>}
      <MaterialTable {...p} />
      <p className="note">These are short-term calculations. Plastic springs creep, relax and soften with heat and moisture; none of that, nor fatigue, is included. Formulas and limits: docs/ENGINEERING_FORMULAS.md.</p>
    </div>
  )
}
