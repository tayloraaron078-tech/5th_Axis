import { StrictMode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import './style.css'
import { call, defaultFolder, desktop, floats, openText, pickFolder, saveProject, type Design, type Issue, type Manufacture, type Material, type MeshData, type Project, type Scope } from './core'
import { Viewer, type Style, type View } from './viewer'
import { Issues, METRICS, PerfChart, Values, type Metric } from './bits'
import { DesignPanel } from './left'
import { EngineeringPage, NeedsPanel } from './engineering'
import { ManufacturePage, SettingsPanel } from './manufacture'
import { loadSim, SimPanel, Transport, useSim, type Sim } from './simulation'
import { CalibrationPage } from './calibration'
import { fmt, fromShown, show, time, unitOf, type Units } from './units'

const TABS = ['Design', 'Engineering', 'Manufacture', 'Simulation', 'Calibration'] as const
type Tab = (typeof TABS)[number]
const FILES: [string, string][] = [['project', 'Project (.hforge)'], ['step', 'STEP solid'], ['stl', 'STL mesh'], ['3mf', '3MF mesh'], ['obj', 'OBJ mesh'], ['gcode', 'G-code'], ['pdf', 'Specification (PDF)'], ['png', 'Picture (PNG)'], ['validation', 'Check report (JSON)'], ['performance_csv', 'Force table (CSV)'], ['toolpath_csv', 'Toolpath table (CSV)']]
interface Defaults { project: Project; materials: Material[]; version: string }

function App({ d }: { d: Defaults }) {
  // ---- project, undo, recovery
  const [hist, setHist] = useState<{ list: Project[]; at: number }>(() => {
    try { const r = localStorage.hfRecover; if (r) { const p = JSON.parse(r); if (p.format === d.project.format && p.version === d.project.version) return { list: [p], at: 0 } } } catch { /* start fresh */ }
    return { list: [d.project], at: 0 }
  })
  const project = hist.list[hist.at]
  const [path, setPath] = useState<string | null>(null)
  const [saved, setSaved] = useState<Project | null>(localStorage.hfRecover ? null : project)
  const [toast, setToast] = useState<{ text: string; bad?: boolean } | null>(null)
  const fail = useCallback((e: unknown) => setToast({ text: String((e as Error)?.message ?? e), bad: true }), [])
  useEffect(() => { if (toast) { const t = setTimeout(() => setToast(null), toast.bad ? 9000 : 6000); return () => clearTimeout(t) } }, [toast])
  const edit = useCallback((f: (p: Project) => void) => setHist((h) => {
    const p = structuredClone(h.list[h.at])
    f(p)
    if (JSON.stringify(p) === JSON.stringify(h.list[h.at])) return h
    const list = [...h.list.slice(0, h.at + 1), p].slice(-100)
    return { list, at: list.length - 1 }
  }), [])
  const undo = () => setHist((h) => ({ ...h, at: Math.max(0, h.at - 1) })), redo = () => setHist((h) => ({ ...h, at: Math.min(h.list.length - 1, h.at + 1) }))
  useEffect(() => { try { localStorage.hfRecover = JSON.stringify(project) } catch { /* storage full */ } }, [project])
  const dirty = saved !== project
  const discard = () => !dirty || confirm('This project has changes that are not saved. Continue without saving?')
  const load = (p: Project, at: string | null) => { setHist({ list: [p], at: 0 }); setSaved(p); setPath(at) }
  const doNew = () => discard() && load(structuredClone(d.project), null)
  const doOpen = async () => { if (!discard()) return; try { const f = await openText('hforge'); if (f) load(await call<Project>('open_project', { text: f.text }), f.path) } catch (e) { fail(e) } }
  const doSave = async (as = false) => { try { const p = await saveProject(await call<string>('save_project', { project }), project.name, as ? null : path); if (p) { if (desktop) setPath(p); setSaved(project); setToast({ text: 'Saved ' + p }) } } catch (e) { fail(e) } }

  // ---- preferences
  const [tab, setTab] = useState<Tab>('Design')
  const [units, setUnits] = useState<Units>(localStorage.hfUnits === 'imperial' ? 'imperial' : 'metric')
  const [light, setLight] = useState(localStorage.hfTheme === 'light')
  const v = useRef<Viewer | null>(null)
  const [viewer, setViewer] = useState<Viewer | null>(null)
  const canvas = useCallback((el: HTMLCanvasElement | null) => {
    if (el && !v.current) { v.current = new Viewer(el); setViewer(v.current); if (import.meta.env.DEV) (window as unknown as { hf: Viewer }).hf = v.current }
  }, [])
  useEffect(() => { document.documentElement.dataset.theme = light ? 'light' : 'dark'; localStorage.hfTheme = light ? 'light' : 'dark'; v.current?.theme() }, [light])
  useEffect(() => { localStorage.hfUnits = units }, [units])

  // ---- design: a quick coarse answer first, then the fine one
  const [design, setDesign] = useState<Design | null>(null)
  const [error, setError] = useState<string | null>(null)
  const shape = JSON.stringify([project.spec, project.material, project.working_load, project.tests, project.active_test])
  useEffect(() => {
    let live = true
    const run = async (quality: number) => {
      const r = await call<Design>('design', { project, quality })
      if (!live) return
      setDesign(r)
      setError(null)
      const s = project.spec
      viewer?.setDesign(r.mesh, floats(r.centerline), r.starts, Math.max(s.outer_diameter, ...(s.family === 'barrel' ? [s.mid_diameter] : []), ...(s.family === 'custom_profile' ? s.diameter_points.map((q) => q[1]) : [])), s.free_length)
    }
    const a = setTimeout(() => run(24).then(() => { if (live) b = setTimeout(() => run(72).catch(() => {}), 250) }, (e) => { if (live) { setError(String(e)); setDesign(null) } }), 30)
    let b: ReturnType<typeof setTimeout>
    return () => { live = false; clearTimeout(a); clearTimeout(b) }
  }, [shape, viewer])

  // ---- squeeze
  const [push, setPush] = useState(0)
  const [loaded, setLoaded] = useState<{ displacement: number; length: number } | null>(null)
  useEffect(() => { setPush(0); setLoaded(null) }, [shape])
  useEffect(() => {
    if (!viewer || !design) return
    if (push === 0) { setLoaded(null); viewer.setLoaded(null, design.mesh); return }
    let live = true
    const t = setTimeout(() => call<{ mesh: MeshData; displacement: number; length: number }>('deform', { project, fraction: push }).then((r) => { if (live) { viewer.setLoaded(r.mesh, design.mesh); setLoaded(r) } }, fail), 15)
    return () => { live = false; clearTimeout(t) }
  }, [push, viewer, design])

  // ---- manufacture + simulation, only while looked at
  const [man, setMan] = useState<Manufacture | null>(null)
  const [busy, setBusy] = useState(false)
  const [scope, setScope] = useState<Scope>('full')
  const [sim, setSim] = useState<Sim | null>(null)
  const jobKey = JSON.stringify([project.spec, project.settings, project.machine, project.material, project.name, scope])
  const wantJob = tab === 'Manufacture' || tab === 'Simulation'
  const made = useRef('')
  useEffect(() => {
    if (made.current !== jobKey) { setMan(null); setSim(null) }
    if (!wantJob || !viewer || (made.current === jobKey && man)) return
    let live = true
    setBusy(true)
    const t = setTimeout(async () => {
      try {
        const m = await call<Manufacture>('manufacture', { project, scope })
        const s = m.error ? null : await loadSim(project, scope)
        if (!live) return
        made.current = jobKey
        viewer.setMachine(project.machine)
        viewer.setSim(s?.data ?? null)
        setMan(m)
        setSim(s)
      } catch (e) { if (live) { fail(e); setMan({ error: String(e), strategies: [] }) } } finally { if (live) setBusy(false) }
    }, 250)
    return () => { live = false; clearTimeout(t); setBusy(false) }
  }, [jobKey, wantJob, viewer])
  useEffect(() => { viewer?.mode(tab === 'Simulation') }, [viewer, tab])
  const ctl = useSim(viewer, sim)

  // ---- view options
  const [style, setStyle] = useState<Style>('solid')
  const [opt, setOpt] = useState({ center: false, dims: true, grid: true, ortho: false, cut: false })
  useEffect(() => { if (viewer) { viewer.style(style); viewer.toggles(opt); viewer.projection(opt.ortho); viewer.section(opt.cut) } }, [viewer, style, opt])

  // ---- keys
  const [gen, setGen] = useState(false)
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).matches?.('input:not([type=range]):not([type=checkbox]), textarea')
      const c = e.ctrlKey || e.metaKey, x = e.key.toLowerCase()
      const hit = (f: () => void) => { e.preventDefault(); f() }
      if (c && x === 's') hit(() => doSave(e.shiftKey))
      else if (c && x === 'o') hit(doOpen)
      else if (c && x === 'g') hit(() => setGen(true))
      else if (c && !typing && x === 'z') hit(e.shiftKey ? redo : undo)
      else if (c && !typing && x === 'y') hit(redo)
      else if (!c && !typing && x === 'f') viewer?.view('iso')
      else if (!c && !typing && x === ' ' && tab === 'Simulation' && !(e.target as HTMLElement).matches?.('button')) hit(() => ctl.setPlay(!ctl.play))
    }
    addEventListener('keydown', k)
    return () => removeEventListener('keydown', k)
  })

  const issues: Issue[] = useMemo(() => (error ? [{ severity: 'critical', code: 'design', message: error, line: null }] : design?.issues ?? []), [error, design])
  const crit = issues.some((i) => i.severity === 'critical')
  const mech = design?.mechanics ?? null
  const val = (k: string) => mech?.values.find((x) => x.key === k)?.value ?? null
  const [metric, setMetric] = useState<Metric>('force')
  const show3d = tab === 'Design' || tab === 'Simulation'
  const ctx = { project, units, edit, fail }

  return (
    <div className="app">
      <header>
        <div className="bar">
          <button onClick={doNew}>New</button><button title="Ctrl+O" onClick={doOpen}>Open</button><button title="Ctrl+S, Ctrl+Shift+S to save as" onClick={() => doSave()}>Save</button>
          <button title="Ctrl+Z" disabled={hist.at === 0} onClick={undo}>Undo</button><button title="Ctrl+Y" disabled={hist.at === hist.list.length - 1} onClick={redo}>Redo</button>
          <span className="sep" />
          <input className="name" aria-label="Project name" key={project.name} defaultValue={project.name} onBlur={(e) => { const n = e.target.value.trim(); if (n) edit((p) => { p.name = n }); else e.target.value = project.name }} />
          <span className="note">{dirty ? 'not saved' : 'saved'}</span>
          <span className="grow" />
          <span className="note" title={project.machine.source}>{project.machine.name}</span><span className="sep" />
          <select aria-label="Units" value={units} onChange={(e) => setUnits(e.target.value as Units)}><option value="metric">mm, N</option><option value="imperial">in, lbf</option></select>
          <button onClick={() => setLight(!light)}>{light ? 'Dark' : 'Light'}</button>
          <button className="main" title="Ctrl+G" onClick={() => setGen(true)}>Generate</button>
        </div>
        <div className="bar" style={{ paddingBlock: 0 }}><div className="tabs" role="tablist">{TABS.map((t) => <button key={t} role="tab" aria-selected={t === tab} onClick={() => setTab(t)}>{t}</button>)}</div></div>
      </header>
      <main className="work" style={tab === 'Calibration' ? { gridTemplateColumns: 'minmax(0, 1fr) 330px' } : tab === 'Simulation' ? { gridTemplateColumns: 'minmax(0, 1fr) 380px' } : undefined}>
        {tab !== 'Calibration' && tab !== 'Simulation' && <div className="panel left">
          {tab === 'Design' && <DesignPanel {...ctx} materials={d.materials} pitch={val('pitch')} />}
          {tab === 'Engineering' && <NeedsPanel {...ctx} />}
          {tab === 'Manufacture' && <SettingsPanel {...ctx} defaults={d.project.settings} />}
        </div>}
        <div className="sim" style={show3d ? undefined : { display: 'none' }}>
          <div className="view">
            <canvas ref={canvas} aria-label="3D view: drag to turn, right-drag to move, wheel to zoom" />
            <div className="tools">
              {(['iso', 'front', 'side', 'top'] as View[]).map((x) => <button key={x} title={x === 'iso' ? 'Fit everything in view (F)' : ''} onClick={() => viewer?.view(x)}>{{ iso: 'Fit', front: 'Front', side: 'Side', top: 'Top' }[x]}</button>)}
              <button className={opt.ortho ? 'on' : ''} aria-pressed={opt.ortho} title="No perspective" onClick={() => setOpt({ ...opt, ortho: !opt.ortho })}>Parallel</button>
              {tab === 'Design' && <>
                <select aria-label="Display" value={style} onChange={(e) => setStyle(e.target.value as Style)}><option value="solid">Solid</option><option value="clear">Transparent</option><option value="wire">Mesh lines</option></select>
                {([['cut', 'Cut open'], ['center', 'Centre line'], ['dims', 'Dimensions'], ['grid', 'Grid']] as const).map(([k, n]) => <button key={k} className={opt[k] ? 'on' : ''} aria-pressed={opt[k]} onClick={() => setOpt({ ...opt, [k]: !opt[k] })}>{n}</button>)}
              </>}
            </div>
            {tab === 'Design' && design && opt.dims && viewer && <Dims v={viewer} project={project} units={units} edit={edit} />}
            {tab === 'Design' && design && <div className="load">
              <label htmlFor="push">Compress</label><input id="push" type="range" min={0} max={1} step={0.01} value={push} onChange={(e) => setPush(+e.target.value)} />
              <b>{loaded ? `${show(loaded.displacement, 'mm', units)} → ${show(loaded.length, 'mm', units)} long` : 'free'}</b>
              {loaded && <small>Shape from the same coil-by-coil model as the force curve. It is not a finite-element simulation.</small>}
            </div>}
          </div>
          {tab === 'Simulation' && <Transport c={ctl} sim={sim} v={viewer} scope={scope} setScope={setScope} issues={man?.issues ?? []} />}
        </div>
        {tab === 'Engineering' && <EngineeringPage {...ctx} mech={mech} />}
        {tab === 'Manufacture' && <ManufacturePage {...ctx} m={man} busy={busy} current={d.project.machine} />}
        {tab === 'Calibration' && <CalibrationPage {...ctx} />}
        <div className="panel right">
          {tab === 'Simulation' ? (man?.error ? <section className="box"><Issues list={[{ severity: 'critical', code: '', message: man.error, line: null }]} /></section> : <SimPanel c={ctl} sim={sim} issues={man?.issues ?? []} busy={busy} />) : <>
            {tab === 'Manufacture' && man && !man.error && <section className="box"><h2>Winding checks</h2><Issues list={man.issues ?? []} onLine={(n) => { setTab('Simulation'); setTimeout(() => ctl.toLine(n)) }} /></section>}
            <section className="box"><h2>Design checks</h2><Issues list={issues} /></section>
            {mech && tab !== 'Engineering' && <>
              <section className="box"><div className="seg">{(Object.keys(METRICS) as Metric[]).map((m) => <button key={m} className={m === metric ? 'on' : ''} aria-pressed={m === metric} onClick={() => setMetric(m)}>{{ force: 'Force', rate: 'Rate', stress: 'Stress', closed_turns: 'Coils' }[m]}</button>)}</div><PerfChart mech={mech} metric={metric} units={units} /></section>
              <section className="box"><h2>Calculated</h2><Values list={mech.values} units={units} /></section>
            </>}
          </>}
        </div>
      </main>
      <footer className="status">
        <span>Geometry <b>{error ? 'not possible' : crit ? 'has errors' : design ? (design.watertight ? 'OK' : 'not closed') : '…'}</b></span>
        <span>Winding <b>{busy ? 'checking…' : !man ? 'not checked' : man.error || !man.exportable ? 'blocked' : man.machine_ready ? 'ready' : 'draft, machine not verified'}</b></span>
        <span>Mass <b>{show(val('mass'), 'g', units)}</b></span>
        {man?.stats && <span>Motion time <b>{time(man.stats.seconds)}</b></span>}
        <span className="grow" /><span>HelixForge {d.version}</span>
      </footer>
      {gen && <Generate project={project} png={() => { if (!viewer) return null; if (tab === 'Simulation') viewer.mode(false); const p = viewer.png(); if (tab === 'Simulation') viewer.mode(true); return p }} close={() => setGen(false)} blocked={crit} />}
      {toast && <div className={'toast' + (toast.bad ? ' bad' : '')} role="status">{toast.text}</div>}
    </div>
  )
}

/** Clickable dimensions that follow the model. */
function Dims(p: { v: Viewer; project: Project; units: Units; edit: (f: (p: Project) => void) => void }) {
  const [, redraw] = useState(0)
  const [open, setOpen] = useState<number | null>(null)
  useEffect(() => p.v.onMove(() => redraw((n) => n + 1)), [p.v])
  const s = p.project.spec, r = s.outer_diameter / 2
  const list: [string, number, [number, number, number], (q: Project, v: number) => void][] = [
    ['Free length', s.free_length, [r + 5, 0, s.free_length / 2], (q, v) => { q.spec.free_length = v }],
    ['Outside diameter', s.outer_diameter, [0, 0, s.free_length + 5], (q, v) => { q.spec.outer_diameter = v }],
  ]
  return <>{list.map(([n, v, at, set], i) => {
    const [x, y] = p.v.project(...at)
    return open === i
      ? <div key={n} className="dim" style={{ left: x, top: y }}><input autoFocus aria-label={n} defaultValue={fmt(v, 'mm', p.units)} onFocus={(e) => e.target.select()} onBlur={(e) => { const w = fromShown(Number(e.target.value.replace(',', '.')), 'mm', p.units); setOpen(null); if (w > 0 && w <= 400) p.edit((q) => set(q, w)) }} onKeyDown={(e) => { if (e.key === 'Enter') e.currentTarget.blur(); if (e.key === 'Escape') setOpen(null) }} /></div>
      : <button key={n} className="dim" style={{ left: x, top: y }} title={`${n}: click to change`} onClick={() => setOpen(i)}>{fmt(v, 'mm', p.units)} {unitOf('mm', p.units)}</button>
  })}</>
}

function Generate(p: { project: Project; png: () => string | null; close: () => void; blocked: boolean }) {
  const [kinds, setKinds] = useState<string[]>(() => { try { return JSON.parse(localStorage.hfKinds) } catch { return FILES.map((f) => f[0]).filter((k) => !['obj', 'toolpath_csv'].includes(k)) } })
  const [folder, setFolder] = useState<string>(localStorage.hfFolder ?? '')
  const [busy, setBusy] = useState(false)
  const [r, setR] = useState<{ folder: string; files: string[]; skipped: [string, string][]; machine_ready: boolean } | null>(null)
  const [err, setErr] = useState('')
  useEffect(() => { if (!folder) defaultFolder().then(setFolder, () => {}) }, [])
  const box = useCallback((e: HTMLDialogElement | null) => { if (e && !e.open) e.showModal() }, [])
  const go = async () => {
    setBusy(true); setErr(''); setR(null)
    try {
      localStorage.hfKinds = JSON.stringify(kinds); localStorage.hfFolder = folder
      setR(await call('generate', { project: p.project, folder, kinds, png: kinds.includes('png') ? p.png() : null }))
    } catch (e) { setErr(String(e)) } finally { setBusy(false) }
  }
  return (
    <dialog ref={box} onClose={p.close}>
      <h1>Generate “{p.project.name}”</h1>
      <div className="picks" style={{ margin: '12px 0' }}>{FILES.map(([k, n]) => <label key={k}><input type="checkbox" checked={kinds.includes(k)} onChange={(e) => setKinds(e.target.checked ? [...kinds, k] : kinds.filter((x) => x !== k))} /> {n}</label>)}</div>
      <div className="row"><input style={{ flex: 1 }} aria-label="Output folder" placeholder="Output folder" value={folder} onChange={(e) => setFolder(e.target.value)} />{desktop && <button onClick={async () => { const f = await pickFolder(); if (f) setFolder(f) }}>Choose…</button>}</div>
      <p className="note">Files go into a folder named after the project. Existing files with the same name are replaced. Nothing is sent to the printer.</p>
      {p.blocked && <p className="banner bad">The design has errors, so G-code will not be written.</p>}
      {err && <p className="banner bad">{err}</p>}
      {r && <div className="banner" style={{ borderColor: 'var(--accent)' }}><b>{r.files.length} files in {r.folder}</b>
        {r.skipped.length > 0 && <ul>{r.skipped.map(([f, w]) => <li key={f}>Not written: {f}. {w}</li>)}</ul>}
        {kinds.includes('gcode') && !r.machine_ready && <p>G-code files are marked DRAFT until the machine checks are done. Run them in order 1, 2, 3, then the full file.</p>}</div>}
      <div className="row" style={{ justifyContent: 'flex-end', marginTop: 12 }}><button onClick={p.close}>Close</button><button className="main" disabled={busy || !folder.trim() || !kinds.length} onClick={go}>{busy ? 'Working…' : 'Generate'}</button></div>
    </dialog>
  )
}

const root = createRoot(document.getElementById('root')!)
call<Defaults>('defaults').then(
  (d) => root.render(<StrictMode><App d={d} /></StrictMode>),
  (e) => root.render(<p style={{ padding: 20 }}>HelixForge could not start: {String(e)}</p>),
)
