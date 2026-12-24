export type Units = 'metric' | 'imperial'
const f: Record<string, [string, number, number]> = {
  // metric unit: [imperial unit, factor, decimals]
  mm: ['in', 1 / 25.4, 4], N: ['lbf', 0.224809, 3], 'N/mm': ['lbf/in', 5.710147, 3], MPa: ['psi', 145.0377, 0], g: ['oz', 0.035274, 3],
  J: ['in·lbf', 8.850746, 3], 'mm3': ['in³', 6.102374e-5, 4], 'mm³': ['in³', 6.102374e-5, 4],
}
export const unitOf = (u: string, s: Units) => (s === 'imperial' && f[u] ? f[u][0] : u.replace('mm3', 'mm³').replace('deg', '°'))
export const toShown = (v: number, u: string, s: Units) => (s === 'imperial' && f[u] ? v * f[u][1] : v)
export const fromShown = (v: number, u: string, s: Units) => (s === 'imperial' && f[u] ? v / f[u][1] : v)
export function fmt(v: number | null | undefined, u: string, s: Units): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return '–'
  const x = toShown(v, u, s)
  const d = s === 'imperial' && f[u] ? f[u][2] : Math.abs(x) >= 1000 ? 0 : Math.abs(x) >= 100 ? 1 : Math.abs(x) >= 1 ? 2 : 3
  return x.toFixed(d)
}
export const show = (v: number | null | undefined, u: string, s: Units) => (v === null || v === undefined ? 'unknown' : `${fmt(v, u, s)} ${unitOf(u, s)}`.trim())
export const time = (s: number) => {
  const m = Math.round(s / 60)
  return s < 90 ? `${Math.round(s)} s` : m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')} min`
}
