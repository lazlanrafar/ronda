/** Geometry of the project canvas. Pure, so that it can be tested without a browser. */
export type Box = { x: number; y: number; w: number; h: number }
/** Screen = world * k + (x, y). */
export type Camera = { x: number; y: number; k: number }
export type Node = { id: string; x: number; y: number; strips: number; uses: string[] }

export const CARD = { w: 288, h: 144, strip: 44 }
export const ZOOM = { min: 0.25, max: 1.5 }
const GAP = { x: 72, y: 88 }
const LIMIT = 20_000
const CORNER = 6

export const box = (n: Pick<Node, 'x' | 'y' | 'strips'>): Box => ({ x: n.x, y: n.y, w: CARD.w, h: CARD.h + n.strips * CARD.strip })

/** The hub takes whole numbers within these limits. */
export const within = (n: number) => Math.round(Math.min(LIMIT, Math.max(-LIMIT, n)))

const bounds = (boxes: Box[]) => {
  const x = Math.min(...boxes.map((b) => b.x))
  const y = Math.min(...boxes.map((b) => b.y))
  return { x, y, w: Math.max(...boxes.map((b) => b.x + b.w)) - x, h: Math.max(...boxes.map((b) => b.y + b.h)) - y }
}

type Point = [x: number, y: number]

/** Straight pieces with round corners. */
function rounded(points: Point[]): string {
  const step = (from: Point, to: Point, r: number): Point => {
    const length = Math.hypot(to[0] - from[0], to[1] - from[1])
    return length ? [from[0] + ((to[0] - from[0]) / length) * r, from[1] + ((to[1] - from[1]) / length) * r] : from
  }
  const half = (a: Point, b: Point) => Math.hypot(b[0] - a[0], b[1] - a[1]) / 2
  return points
    .map((p, i) => {
      const [before, after] = [points[i - 1], points[i + 1]]
      if (!before) return `M${p}`
      if (!after) return `L${p}`
      const r = Math.min(CORNER, half(before, p), half(p, after))
      return `L${step(p, before, r)} Q${p} ${step(p, after, r)}`
    })
    .join(' ')
}

/** From the service that uses to the one that is used, out of the sides that face each other. */
export function linePath(a: Box, b: Box): string {
  const [ax, ay, bx, by] = [a.x + a.w / 2, a.y + a.h / 2, b.x + b.w / 2, b.y + b.h / 2]
  const apartY = Math.max(b.y - a.y - a.h, a.y - b.y - b.h)
  const apartX = Math.max(b.x - a.x - a.w, a.x - b.x - b.w)
  // With room between the rows a line runs there, and not behind the cards beside it.
  if (apartY >= 32 || apartY >= apartX) {
    const below = by >= ay
    const [from, to] = [below ? a.y + a.h : a.y, below ? b.y : b.y + b.h]
    const mid = (from + to) / 2
    return rounded(ax === bx ? [[ax, from], [bx, to]] : [[ax, from], [ax, mid], [bx, mid], [bx, to]])
  }
  const right = bx >= ax
  const [from, to] = [right ? a.x + a.w : a.x, right ? b.x : b.x + b.w]
  const mid = (from + to) / 2
  return rounded(ay === by ? [[from, ay], [to, by]] : [[from, ay], [mid, ay], [mid, by], [to, by]])
}

const clampZoom = (k: number) => Math.min(ZOOM.max, Math.max(ZOOM.min, k))

/** Zooms so that the point of the screen stays where it is. */
export function zoomAt(c: Camera, x: number, y: number, k: number): Camera {
  const next = clampZoom(k)
  return { x: x - ((x - c.x) / c.k) * next, y: y - ((y - c.y) / c.k) * next, k: next }
}

/** Shows every card in the view, never larger than life. */
export function fit(boxes: Box[], width: number, height: number, pad = Math.min(72, width / 15)): Camera {
  if (!boxes.length) return { x: width / 2, y: height / 2, k: 1 }
  const all = bounds(boxes)
  const k = clampZoom(Math.min(1, (width - 2 * pad) / all.w, (height - 2 * pad) / all.h))
  return { x: width / 2 - (all.x + all.w / 2) * k, y: height / 2 - (all.y + all.h / 2) * k, k }
}

/** The camera moved as little as needed to show one card between these sides of the screen. */
export function reveal(c: Camera, b: Box, width: number, height: number, pad = 32): Camera {
  const shift = (start: number, size: number, room: number) =>
    size + 2 * pad > room ? pad - start : start < pad ? pad - start : start + size > room - pad ? room - pad - start - size : 0
  return { ...c, x: c.x + shift(b.x * c.k + c.x, b.w * c.k, width), y: c.y + shift(b.y * c.k + c.y, b.h * c.k, height) }
}

/** The same zoom with one card in the middle. */
export const center = (c: Camera, b: Box, width: number, height: number): Camera => ({ ...c, x: width / 2 - (b.x + b.w / 2) * c.k, y: height / 2 - (b.y + b.h / 2) * c.k })

/**
 * Finds a place for the cards that have none: those at 0,0 and those exactly on top of another one.
 * Used services come below their users. Cards that were placed stay.
 */
export function arrange(nodes: Node[]): Map<string, { x: number; y: number }> {
  const places = new Map<string, { x: number; y: number }>()
  const taken = new Set(['0,0'])
  const placed: Node[] = []
  for (const n of nodes) {
    const at = `${n.x},${n.y}`
    if (taken.has(at)) continue
    taken.add(at)
    placed.push(n)
    places.set(n.id, { x: n.x, y: n.y })
  }
  const open = nodes.filter((n) => !places.has(n.id))
  const ids = new Set(open.map((n) => n.id))
  const rows = new Map(open.map((n) => [n.id, 0]))
  // One pass per card is enough for the longest chain, and ends a circle.
  for (let pass = 1; pass < open.length; pass++) {
    let moved = false
    for (const n of open) {
      for (const used of n.uses) {
        if (!ids.has(used) || used === n.id || rows.get(used)! > rows.get(n.id)!) continue
        rows.set(used, Math.min(open.length, rows.get(n.id)! + 1))
        moved = true
      }
    }
    if (!moved) break
  }
  const base = placed.length ? bounds(placed.map(box)) : null
  let y = base ? base.y + base.h + GAP.y : 0
  for (const row of [...new Set(rows.values())].sort((a, b) => a - b)) {
    const cards = open.filter((n) => rows.get(n.id) === row)
    const width = cards.length * CARD.w + (cards.length - 1) * GAP.x
    const left = base ? base.x : -width / 2
    cards.forEach((n, i) => places.set(n.id, { x: within(left + i * (CARD.w + GAP.x)), y: within(y) }))
    y += Math.max(...cards.map((n) => box(n).h)) + GAP.y
  }
  return places
}
