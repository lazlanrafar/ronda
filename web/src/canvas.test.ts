import { expect, test } from 'bun:test'
import { arrange, box, CARD, center, fit, linePath, reveal, zoomAt, type Node } from './canvas'

const node = (id: string, uses: string[] = [], x = 0, y = 0): Node => ({ id, x, y, strips: 0, uses })
const at = (x: number, y: number) => ({ x, y, w: 100, h: 50 })

test('a line leaves and enters on the sides that face each other', () => {
  expect(linePath(at(0, 0), at(0, 150))).toBe('M50,50 L50,150')
  expect(linePath(at(0, 150), at(0, 0))).toBe('M50,150 L50,50')
  expect(linePath(at(0, 0), at(300, 0))).toBe('M100,25 L300,25')
  expect(linePath(at(300, 0), at(0, 0))).toBe('M300,25 L100,25')
  expect(linePath(at(0, 0), at(900, 90))).toStartWith('M50,50 L50,64')
})

test('a line has round corners, smaller ones when there is no room', () => {
  expect(linePath(at(0, 0), at(200, 150))).toBe('M50,50 L50,94 Q50,100 56,100 L244,100 Q250,100 250,106 L250,150')
  expect(linePath(at(0, 0), at(4, 150))).toBe('M50,50 L50,98 Q50,100 52,100 L52,100 Q54,100 54,102 L54,150')
  expect(linePath(at(0, 0), at(0, 0))).not.toContain('NaN')
  expect(linePath(at(0, 0), at(20, 10))).not.toContain('NaN')
})

test('zoom keeps the point under the mouse and has limits', () => {
  const c = zoomAt({ x: 10, y: 20, k: 1 }, 110, 220, 0.5)
  expect(c).toEqual({ x: 60, y: 120, k: 0.5 })
  expect(zoomAt({ x: 0, y: 0, k: 1 }, 0, 0, 99).k).toBe(1.5)
  expect(zoomAt({ x: 0, y: 0, k: 1 }, 0, 0, 0).k).toBe(0.25)
})

test('fit shows everything in the middle and never enlarges', () => {
  expect(fit([at(0, 0)], 1000, 500)).toEqual({ x: 450, y: 225, k: 1 })
  const c = fit([at(0, 0), at(1900, 950)], 1144, 644)
  expect(c.k).toBe(0.5)
  expect(c.x).toBeCloseTo(72)
  expect(fit([], 800, 600)).toEqual({ x: 400, y: 300, k: 1 })
})

test('reveal moves only when the card is outside', () => {
  const c = { x: 0, y: 0, k: 1 }
  expect(reveal(c, at(100, 100), 500, 500)).toEqual(c)
  expect(reveal(c, at(450, -10), 500, 500)).toEqual({ x: -82, y: 42, k: 1 })
})

test('center puts a card in the middle', () => {
  expect(center({ x: 9, y: 9, k: 0.5 }, at(100, 100), 500, 300)).toEqual({ x: 175, y: 87.5, k: 0.5 })
})

test('used services come below their users, side by side', () => {
  const places = arrange([node('pg'), node('api', ['pg', 'redis']), node('redis'), node('web', ['api'])])
  const y = (id: string) => places.get(id)!.y
  expect(y('web')).toBeLessThan(y('api'))
  expect(y('api')).toBeLessThan(y('pg'))
  expect(y('pg')).toBe(y('redis'))
  expect(Math.abs(places.get('pg')!.x - places.get('redis')!.x)).toBeGreaterThanOrEqual(CARD.w)
})

test('a circle ends, and cards that were placed stay', () => {
  expect(arrange([node('a', ['b']), node('b', ['a'])]).size).toBe(2)
  expect(arrange([node('a', ['a'])]).get('a')).toEqual({ x: -144, y: 0 })
  const places = arrange([node('a', [], 500, 40), node('b', ['a']), node('c', [], 500, 40)])
  expect(places.get('a')).toEqual({ x: 500, y: 40 })
  expect(places.get('b')!.y).toBeGreaterThanOrEqual(40 + box(node('a')).h)
  expect(places.get('c')).not.toEqual({ x: 500, y: 40 })
})
