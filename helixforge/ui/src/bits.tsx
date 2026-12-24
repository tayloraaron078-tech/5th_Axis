import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import type { Basis, CurvePoint, Issue, Mechanics, Value } from './core'
import { fmt, fromShown, show, toShown, unitOf, type Units } from './units'

/** Number input. Commits on Enter or when leaving the field; arrow keys step. */
export function Num(p: { label: string; help: string; value: number; unit?: string; units: Units; step?: number; min?: number; max?: number; onChange: (v: number) => void; disabled?: boolean }) {
  const u = p.unit ?? ''
  const text = () => String(+toShown(p.value, u, p.units).toFixed(p.units === 'imperial' && u === 'mm' ? 4 : 3))
  const [t, setT] = useState(text())
  const [bad, setBad] = useState(false)
  useEffect(() => { setT(text()); setBad(false) }, [p.value, p.units])
  const id = useId()
  const commit = (s: string) => {
    const v = fromShown(Number(s.replace(',', '.')), u, p.units)
    if (s.trim() === '' || !Number.isFinite(v) || (p.min !== undefined && v < p.min - 1e-9) || (p.max !== undefined && v > p.max + 1e-9)) return setBad(true)
    setBad(false)
    if (Math.abs(v - p.value) > 1e-9) p.onChange(v)
  }
  const range = p.min !== undefined && p.max !== undefined ? ` (${fmt(p.min, u, p.units)} to ${fmt(p.max, u, p.units)})` : ''
  return (
    <div className="f">
      <span title={p.help}><label htmlFor={id}>{p.label}</label></span>
      <div className="n">
        <input id={id} className={bad ? 'bad' : ''} aria-invalid={bad} title={bad ? `Enter a number${range}` : p.help} inputMode="decimal" value={t} disabled={p.disabled}
          onChange={(e) => setT(e.target.value)} onBlur={() => commit(t)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') commit(t)
            if (e.key === 'Escape') { setT(text()); setBad(false) }
            if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
              e.preventDefault()
              commit(String(+(toShown(p.value, u, p.units) + (e.key === 'ArrowUp' ? 1 : -1) * toShown(p.step ?? 1, u, p.units)).toFixed(5)))
            }
          }} />
        <em>{unitOf(u, p.units)}</em>
      </div>
    </div>
  )
}
export function Pick<T extends string>(p: { label: string; help: string; value: T; options: [T, string][]; onChange: (v: T) => void }) {
  const id = useId()
  return (
    <div className="f">
      <span title={p.help}><label htmlFor={id}>{p.label}</label></span>
      <select id={id} title={p.help} value={p.value} onChange={(e) => p.onChange(e.target.value as T)}>
        {p.options.map(([v, t]) => <option key={v} value={v}>{t}</option>)}
      </select>
    </div>
  )
}
export const Group = (p: { title: string; open?: boolean; children: ReactNode }) => (
  <details open={p.open}><summary>{p.title}</summary><div className="box">{p.children}</div></details>
)

export function Issues(p: { list: Issue[]; onLine?: (n: number) => void }) {
  const icon = { critical: '✕', warning: '!', info: 'i' }, word = { critical: 'Error', warning: 'Warning', info: 'Note' }
  if (!p.list.length) return <p className="note">No problems found.</p>
  return <>{p.list.map((i, n) => (
    <div key={n} className={'issue i-' + i.severity}>
      <i aria-hidden>{icon[i.severity]}</i>
      <div><b>{word[i.severity]}.</b> {i.message}{i.line && p.onLine && <> <button className="link" onClick={() => p.onLine!(i.line!)}>Show line {i.line}</button></>}</div>
    </div>
  ))}</>
}

const BASIS: Record<Basis, [string, string]> = {
  theoretical: ['Theory', 'Follows from the geometry alone.'],
  calibrated: ['Calibrated', 'Uses the stiffness measured on your own test spring.'],
  estimate: ['Estimate', 'Uses data-sheet material values. A printed spring can differ a lot.'],
  unsupported: ['Unknown', 'Not enough material data to calculate this.'],
}
export const BasisTag = ({ b }: { b: Basis }) => <span className="basis" title={BASIS[b][1]}>{BASIS[b][0]}</span>
export function Values(p: { list: Value[]; units: Units }) {
  return (
    <table><tbody>{p.list.map((v) => (
      <tr key={v.key}>
        <td title={v.note}>{v.label}</td>
        <td className="r">{show(v.value, v.unit, p.units)}{v.low !== null && v.high !== null && <small>{fmt(v.low, v.unit, p.units)} to {fmt(v.high, v.unit, p.units)}</small>}</td>
        <td><BasisTag b={v.basis} /></td>
      </tr>
    ))}</tbody></table>
  )
}

const nice = (max: number) => {
  const p = 10 ** Math.floor(Math.log10(max / 4 || 1)), s = [1, 2, 5, 10].find((k) => k * p * 4 >= max * 0.999)! * p
  return Array.from({ length: Math.floor(max / s + 1e-6) + 1 }, (_, i) => +(i * s).toPrecision(6))
}
/** One line, one axis. Hover or arrow keys read exact values; "Table" lists them. */
export function Chart(p: { title: string; xs: number[]; ys: number[]; xu: string; yu: string; xl: string; units: Units; basis?: Basis; marks?: [number, number][] }) {
  const [at, setAt] = useState<number | null>(null)
  const [table, setTable] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const X = p.xs.map((v) => toShown(v, p.xu, p.units)), Y = p.ys.map((v) => toShown(v, p.yu, p.units))
  const mk = (p.marks ?? []).map(([a, b]) => [toShown(a, p.xu, p.units), toShown(b, p.yu, p.units)])
  const W = 360, H = 190, L = 44, B = 32, T = 8, R = 10
  const xm = Math.max(...X, ...mk.map((m) => m[0]), 1e-9), ym = Math.max(...Y, ...mk.map((m) => m[1]), 1e-9) * 1.05
  const sx = (v: number) => L + (v / xm) * (W - L - R), sy = (v: number) => H - B - (v / ym) * (H - B - T)
  const d = X.map((x, i) => `${i ? 'L' : 'M'}${sx(x).toFixed(1)} ${sy(Y[i]).toFixed(1)}`).join('')
  return (
    <div className="chart" ref={box}>
      <div className="head"><h2>{p.title} {p.yu && <span className="note">({unitOf(p.yu, p.units)})</span>} {p.basis && <BasisTag b={p.basis} />}</h2>
        <button className="link" onClick={() => setTable(!table)}>{table ? 'Chart' : 'Table'}</button></div>
      {table ? (
        <div style={{ maxHeight: 190, overflow: 'auto' }}><table><thead><tr><th>{p.xl} ({unitOf(p.xu, p.units)})</th><th className="r">{p.title}</th></tr></thead>
          <tbody>{p.xs.map((x, i) => i % Math.ceil(p.xs.length / 40) === 0 && <tr key={i}><td>{fmt(x, p.xu, p.units)}</td><td className="r">{fmt(p.ys[i], p.yu, p.units)}</td></tr>)}</tbody></table></div>
      ) : (
        <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`${p.title} against ${p.xl}`} tabIndex={0}
          onPointerLeave={() => setAt(null)} onBlur={() => setAt(null)}
          onPointerMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect(), x = (((e.clientX - r.left) / r.width) * W - L) / (W - L - R) * xm
            let k = 0
            X.forEach((v, i) => { if (Math.abs(v - x) < Math.abs(X[k] - x)) k = i })
            setAt(k)
          }}
          onKeyDown={(e) => { const s = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (s) { e.preventDefault(); setAt(Math.min(X.length - 1, Math.max(0, (at ?? 0) + s * Math.ceil(X.length / 40)))) } }}>
          {nice(ym).map((v) => <g key={v}><line x1={L} x2={W - R} y1={sy(v)} y2={sy(v)} stroke="var(--line)" strokeWidth={v ? 0.7 : 1.2} /><text x={L - 6} y={sy(v) + 4} textAnchor="end">{v}</text></g>)}
          {nice(xm).map((v) => <text key={v} x={sx(v)} y={H - B + 14} textAnchor="middle">{v}</text>)}
          <text x={(L + W - R) / 2} y={H - 3} textAnchor="middle">{p.xl} ({unitOf(p.xu, p.units)})</text>
          <path d={d} fill="none" stroke="var(--series)" strokeWidth={2} strokeLinejoin="round" />
          {mk.map((m, i) => <circle key={i} cx={sx(m[0])} cy={sy(m[1])} r={4.5} fill="var(--warn)" stroke="var(--panel)" strokeWidth={2} />)}
          {at !== null && X[at] !== undefined && <><line x1={sx(X[at])} x2={sx(X[at])} y1={T} y2={H - B} stroke="var(--dim)" /><circle cx={sx(X[at])} cy={sy(Y[at])} r={4} fill="var(--series)" stroke="var(--panel)" strokeWidth={2} /></>}
        </svg>
      )}
      {!table && at !== null && X[at] !== undefined && box.current && (
        <div className="tip" style={{ left: `${Math.min(62, (sx(X[at]) / W) * 100)}%`, top: 26 }}>{show(p.xs[at], p.xu, p.units)} → <b>{show(p.ys[at], p.yu, p.units) || '0'}</b></div>
      )}
    </div>
  )
}
export type Metric = 'force' | 'rate' | 'stress' | 'closed_turns'
export const METRICS: Record<Metric, [string, string]> = { force: ['Force', 'N'], rate: ['Spring rate', 'N/mm'], stress: ['Shear stress', 'MPa'], closed_turns: ['Closed coils', ''] }
export function PerfChart(p: { mech: Mechanics; metric: Metric; units: Units }) {
  const c: CurvePoint[] = p.mech.curve
  if (c.length < 2) return <p className="note">This material has no stiffness value, so there is no {METRICS[p.metric][0].toLowerCase()} curve. Enter one in Engineering, or measure a test spring in Calibration.</p>
  return <Chart title={METRICS[p.metric][0]} yu={METRICS[p.metric][1]} xu="mm" xl="Compression" xs={c.map((q) => q.displacement)} ys={c.map((q) => q[p.metric])} units={p.units} basis={p.mech.curve_basis} />
}
