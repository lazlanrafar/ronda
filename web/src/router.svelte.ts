const read = () => ({ path: location.pathname, query: new URLSearchParams(location.search) })

export const route = $state({ current: read() })

addEventListener('popstate', () => (route.current = read()))

export function go(href: string, replace = false) {
  history[replace ? 'replaceState' : 'pushState'](null, '', href)
  const before = route.current.path
  route.current = read()
  if (before !== route.current.path) {
    scrollTo(0, 0)
    document.querySelector('main')?.focus()
  }
}

/** Sets one query parameter and keeps the others. A null value removes it. */
export function setQuery(key: string, value: string | null, replace = true) {
  const query = new URLSearchParams(location.search)
  if (value === null) query.delete(key)
  else query.set(key, value)
  go(location.pathname + (query.size ? `?${query}` : ''), replace)
}

/** Plain left clicks on internal links stay in the app. Everything else is left to the browser. */
document.addEventListener('click', (e) => {
  const a = (e.target as Element).closest?.('a')
  if (!a || a.origin !== location.origin || a.target || e.defaultPrevented) return
  if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
  e.preventDefault()
  go(a.pathname + a.search)
})
