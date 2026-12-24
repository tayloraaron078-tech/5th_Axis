import { useEffect, useState } from 'react'
import { call, type Fit, type Project, type Test } from './core'
import { Chart } from './bits'
import { fromShown, show, toShown, unitOf, type Units } from './units'

export function CalibrationPage(p: { project: Project; units: Units; edit: (f: (p: Project) => void) => void; fail: (e: unknown) => void }) {
  const { project, units: u } = p
  const [sel, setSel] = useState<string | null>(project.active_test ?? project.tests[0]?.id ?? null)
  const [fit, setFit] = useState<Fit | string | null>(null)
  const k = project.tests.findIndex((t) => t.id === sel), t = project.tests[k] as Test | undefined
  useEffect(() => {
    setFit(null)
    if (t) call<Fit>('fit_test', { test: t }).then(setFit, (e) => setFit(String(e)))
  }, [JSON.stringify(t)])
  const change = (f: (t: Test) => void) => p.edit((q) => f(q.tests[k]))
  const add = async () => {
    try {
      const n = await call<Partial<Test>>('new_test', { project })
      const id = 't' + Date.now().toString(36)
      p.edit((q) => { q.tests.push({ id, label: `${project.name}, ${project.material.name}`, points: [], set_after_unloading: null, cycles: null, temperature_c: null, notes: '', ...n } as Test) })
      setSel(id)
    } catch (e) { p.fail(e) }
  }
  const num = (v: number | null, unit: string, set: (v: number | null) => void, label: string) => (
    <input aria-label={label} style={{ width: 90, textAlign: 'right' }} key={label + v + u} defaultValue={v === null ? '' : +toShown(v, unit, u).toFixed(4)} onBlur={(e) => { const s = e.target.value.trim(), x = Number(s.replace(',', '.')); if (s === '') set(null); else if (Number.isFinite(x)) set(fromShown(x, unit, u)); else e.target.value = '' }} />
  )
  const rows = t ? [...t.points, [NaN, NaN]] : []
  return (
    <div className="page">
      <section><h1>Measure a printed spring</h1>
        <ol className="note" style={{ paddingLeft: 18 }}><li>Design a spring and print it. Then choose “New test” here, while that design is still open.</li><li>Let it cool and rest for a day. Stand it on a kitchen scale.</li><li>Press it by a known distance and read the scale after about 10 seconds. 1000 g is 9.81 N.</li><li>Enter at least 3 pairs, spread over the travel you will use.</li></ol>
        <div className="row"><button className="main" onClick={add}>New test from this design</button>
          {project.tests.length > 0 && <select aria-label="Test spring" value={sel ?? ''} onChange={(e) => setSel(e.target.value)}>{project.tests.map((x) => <option key={x.id} value={x.id}>{x.date} {x.label}{x.id === project.active_test ? ' (in use)' : ''}</option>)}</select>}</div>
      </section>
      {t && <div className="two">
        <section>
          <h2>Measurements</h2>
          <input style={{ width: '100%', marginBottom: 8 }} aria-label="Name" key={t.id + t.label} defaultValue={t.label} onBlur={(e) => e.target.value !== t.label && change((x) => { x.label = e.target.value })} />
          <table><thead><tr><th>Compression ({unitOf('mm', u)})</th><th>Force ({unitOf('N', u)})</th><th /></tr></thead><tbody>
            {rows.map((r, i) => {
              const set = (c: 0 | 1) => (v: number | null) => change((x) => { if (v === null) return; if (!x.points[i]) x.points[i] = [0, 0]; x.points[i][c] = v })
              const val = (x: number) => (Number.isNaN(x) ? null : x)
              return <tr key={i}><td>{num(val(r[0]), 'mm', set(0), `Compression ${i + 1}`)}</td><td>{num(val(r[1]), 'N', set(1), `Force ${i + 1}`)}</td><td>{i < t.points.length && <button className="link" onClick={() => change((x) => { x.points.splice(i, 1) })}>Remove</button>}</td></tr>
            })}
          </tbody></table>
          <table style={{ marginTop: 10 }}><tbody>
            <tr><td>Shorter after unloading ({unitOf('mm', u)})</td><td className="r">{num(t.set_after_unloading, 'mm', (v) => change((x) => { x.set_after_unloading = v }), 'Permanent set')}</td></tr>
            <tr><td>Load cycles done</td><td className="r">{num(t.cycles, '', (v) => change((x) => { x.cycles = v === null ? null : Math.max(0, Math.round(v)) }), 'Cycles')}</td></tr>
            <tr><td>Room temperature (°C)</td><td className="r">{num(t.temperature_c, '', (v) => change((x) => { x.temperature_c = v }), 'Temperature')}</td></tr>
          </tbody></table>
          <label className="note">Notes: brand, print settings, drying, resting time<textarea rows={3} style={{ width: '100%' }} key={t.id + t.notes} defaultValue={t.notes} onBlur={(e) => e.target.value !== t.notes && change((x) => { x.notes = e.target.value })} /></label>
        </section>
        <section>
          <h2>Result</h2>
          {fit === null ? null : typeof fit === 'string' ? <p className="note">{fit}</p> : <>
            <Chart title="Force" yu="N" xu="mm" xl="Compression" units={u} xs={[0, ...fit.points.map((q) => q[0])]} ys={[0, ...fit.points.map((q) => q[2])]} marks={fit.points.map((q) => [q[0], q[1]])} basis="calibrated" />
            <div className="legend"><span><i style={{ background: 'var(--series)' }} />Fitted</span><span><i style={{ background: 'var(--warn)', borderRadius: 5 }} />Measured</span></div>
            <table><tbody>
              <tr><td>Effective shear modulus</td><td className="r">{show(fit.g, 'MPa', u)}<small>single points: {show(fit.g_low, 'MPa', u)} to {show(fit.g_high, 'MPa', u)}</small></td></tr>
              <tr><td>Mismatch of the curve</td><td className="r">{fit.rms_percent.toFixed(1)} %</td></tr>
              <tr><td>Tested up to</td><td className="r">{show(fit.max_displacement, 'mm', u)}, {show(fit.max_stress, 'MPa', u)}</td></tr>
            </tbody></table>
            <div className="row" style={{ marginTop: 10 }}><button className={project.active_test === t.id ? 'on' : 'main'} onClick={() => p.edit((q) => { q.active_test = q.active_test === t.id ? null : t.id })}>{project.active_test === t.id ? 'In use. Stop using' : 'Use for this material'}</button></div>
            <p className="note">Used only for the same material. HelixForge warns when a design goes beyond what this spring tested. Set, cycles and temperature are kept as a record; they do not change the result.</p>
          </>}
        </section>
      </div>}
    </div>
  )
}
