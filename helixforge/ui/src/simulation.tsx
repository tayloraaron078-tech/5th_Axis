import { useEffect, useMemo, useRef, useState } from 'react'
import { call, floats, type Issue, type Project, type Scope } from './core'
import { KINDS, type ColorBy, type SimData, type Viewer } from './viewer'
import { Issues } from './bits'
import { time } from './units'

const COLORS: [ColorBy, string, string][] = [['kind', 'Kind', ''], ['speed', 'Bead speed', 'mm/s'], ['flow', 'Flow', 'mm³/s'], ['clearance', 'Head clearance', 'mm'], ['tilt', 'Head tilt', '°'], ['pass', 'Pass', ''], ['time', 'Time', 'min']]
const clock = (s: number) => `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, '0')}:${String(Math.floor(s % 60)).padStart(2, '0')}`

export interface Sim { data: SimData; lines: string[] }
export async function loadSim(project: Project, scope: Scope): Promise<Sim> {
  const [r, text] = await Promise.all([call<Record<string, unknown>>('simulation', { project, scope }), call<string>('gcode', { project, scope })])
  const d: Record<string, unknown> = {}
  for (const [k, v] of Object.entries(r)) d[k] = typeof v === 'string' ? floats(v) : v
  return { data: d as unknown as SimData, lines: text.split('\n') }
}

export function useSim(v: Viewer | null, sim: Sim | null) {
  const [t, setT] = useState(0)
  const [play, setPlay] = useState(false)
  const [rate, setRate] = useState(20)
  const total = sim ? sim.data.t1[sim.data.count - 1] : 0
  const pos = useRef(0)
  const seek = (x: number) => { pos.current = Math.min(total, Math.max(0, x)); setT(pos.current) }
  useEffect(() => { pos.current = 0; setT(0); setPlay(false) }, [sim])
  useEffect(() => {
    if (!play) return
    let last = performance.now(), id = 0
    const f = (n: number) => {
      const x = pos.current + ((n - last) / 1000) * rate
      last = n
      seek(x)
      if (x >= total) setPlay(false)
      else id = requestAnimationFrame(f)
    }
    id = requestAnimationFrame(f)
    return () => cancelAnimationFrame(id)
  }, [play, rate, total])
  const at = useMemo(() => (v && sim ? v.seek(t) : null), [v, sim, t])
  const i = at?.i ?? 0
  const line = sim ? sim.data.line[i] : 0
  /** Move that belongs to a G-code line. */
  const toLine = (n: number) => {
    if (!sim) return
    let lo = 0, hi = sim.data.count - 1
    while (lo < hi) { const k = (lo + hi) >> 1; if (sim.data.line[k] < n) lo = k + 1; else hi = k }
    setPlay(false)
    seek(sim.data.t1[lo])
  }
  const step = (n: number) => { if (sim) { setPlay(false); seek(sim.data.t1[Math.min(sim.data.count - 1, Math.max(0, i + n))]) } }
  return { t, total, seek, play, setPlay, rate, setRate, at, i, line, toLine, step }
}
export type SimCtl = ReturnType<typeof useSim>

export function Transport(p: { c: SimCtl; sim: Sim | null; v: Viewer | null; scope: Scope; setScope: (s: Scope) => void; issues: Issue[] }) {
  const { c, sim } = p
  const [by, setBy] = useState<ColorBy>('kind')
  const [follow, setFollow] = useState(false)
  const range = useMemo(() => (sim && p.v ? p.v.paint(by) : null), [sim, p.v, by])
  useEffect(() => { if (p.v) p.v.follow = follow }, [p.v, follow])
  const d = sim?.data
  const jumpKind = (k: number) => { if (d) { const n = d.kind.indexOf(k); if (n >= 0) { c.setPlay(false); c.seek(d.t0[n]) } } }
  const pass = (n: number) => { if (!d) return; let k = c.i; const now = d.pass[k]; while (k >= 0 && k < d.count && d.pass[k] === now) k += n; if (k >= 0 && k < d.count) { c.setPlay(false); c.seek(d.t1[k]) } }
  const warn = p.issues.filter((i) => i.line).map((i) => i.line!)
  return (
    <div className="play">
      <input type="range" aria-label="Time" min={0} max={c.total || 1} step="any" value={c.t} disabled={!sim} onChange={(e) => { c.setPlay(false); c.seek(+e.target.value) }} />
      <div className="row">
        <button className="main" disabled={!sim} onClick={() => { if (!c.play && c.t >= c.total) c.seek(0); c.setPlay(!c.play) }}>{c.play ? 'Pause' : 'Play'}</button>
        <button disabled={!sim} title="Back to the start" onClick={() => { c.setPlay(false); c.seek(0) }}>Restart</button>
        <button disabled={!sim} title="One move back" onClick={() => c.step(-1)}>◂ Move</button><button disabled={!sim} title="One move on" onClick={() => c.step(1)}>Move ▸</button>
        <button disabled={!sim} onClick={() => pass(-1)}>◂ Pass</button><button disabled={!sim} onClick={() => pass(1)}>Pass ▸</button>
        <button disabled={!sim} onClick={() => jumpKind(5)}>Go to winding</button>
        {warn.length > 0 && <button onClick={() => c.toLine(warn.find((l) => l > c.line) ?? warn[0])}>Next problem</button>}
        <span className="grow" />
        <label>Speed <select value={c.rate} onChange={(e) => c.setRate(+e.target.value)}>{[1, 5, 20, 100, 500].map((r) => <option key={r} value={r}>{r}×</option>)}</select></label>
        <label><input type="checkbox" checked={follow} onChange={(e) => setFollow(e.target.checked)} /> Follow nozzle</label>
      </div>
      <div className="row">
        <label>File <select value={p.scope} onChange={(e) => p.setScope(e.target.value as Scope)}><option value="full">Mandrel and spring</option><option value="mandrel_only">Mandrel only</option><option value="dry_run">Dry run</option></select></label>
        <label>Colour <select value={by} onChange={(e) => setBy(e.target.value as ColorBy)}>{COLORS.map(([k, n]) => <option key={k} value={k}>{n}</option>)}</select></label>
        <div className="legend">{by === 'kind' ? <><span><i style={{ background: '#e76624' }} />Spring</span><span><i style={{ background: '#7d858c' }} />Mandrel and brim</span><span><i style={{ background: '#00a888' }} />Priming</span></>
          : range && <><span>{range[0].toFixed(1)}</span><div className="ramp" /><span>{range[1].toFixed(1)} {COLORS.find((x) => x[0] === by)![2]}</span></>}</div>
      </div>
    </div>
  )
}

export function SimPanel(p: { c: SimCtl; sim: Sim | null; issues: Issue[]; busy: boolean }) {
  const { c, sim } = p, ROWS = 20
  const [top, setTop] = useState(0)
  const n = sim?.lines.length ?? 0
  useEffect(() => { setTop(Math.max(0, Math.min(n - ROWS, c.line - 1 - ROWS / 2))) }, [c.line, n])
  if (!sim) return <section className="box"><p className="note">{p.busy ? 'Preparing the simulation…' : 'There is no toolpath to show.'}</p></section>
  const d = sim.data, i = c.i, j = c.at?.j
  const row = (k: string, v: string) => <tr key={k}><td>{k}</td><td className="r">{v}</td></tr>
  return <>
    <section className="box"><h2>Position</h2><table><tbody>
      {j && [row('X', j.x.toFixed(2)), row('Y', j.y.toFixed(2)), row('Z', j.z.toFixed(2)), row('B (tilt)', j.b.toFixed(1) + '°'), row('C (table)', j.c.toFixed(1) + '°')]}
      {row('E, this move', d.e[i].toFixed(4) + ' mm')}{row('F', d.f[i].toFixed(1) + ' mm/min')}
      {row('Table speed', d.table_speed[i].toFixed(0) + '°/s')}{row('Flow', d.flow[i].toFixed(2) + ' mm³/s')}
      {row('Head clearance', d.clearance[i] > 98 ? 'far away' : d.clearance[i].toFixed(1) + ' mm')}
      {row('Doing', `${KINDS[d.kind[i]]}, pass ${d.pass[i]}`)}{row('Elapsed', clock(c.t))}{row('Remaining', clock(c.total - c.t))}
    </tbody></table><p className="note">Time covers motion only ({time(c.total)}). Head shapes are simplified estimates.</p></section>
    <section className="box"><div className="head"><h2>G-code</h2>
      <form onSubmit={(e) => { e.preventDefault(); const v = +new FormData(e.currentTarget).get('l')!; if (v > 0) c.toLine(v) }}><input name="l" style={{ width: 70 }} aria-label="Go to line" placeholder="Line…" /> <button>Go</button></form></div>
      <div className="code" onWheel={(e) => setTop((t) => Math.max(0, Math.min(n - ROWS, Math.round(t + e.deltaY / 30))))}>
        {sim.lines.slice(top, top + ROWS).map((l, k) => <div key={top + k} className={top + k + 1 === c.line ? 'now' : ''} title={l} onClick={() => c.toLine(top + k + 1)}><span>{top + k + 1}</span>{l}</div>)}
      </div></section>
    <section className="box"><h2>Findings</h2><Issues list={p.issues} onLine={c.toLine} /></section>
  </>
}
