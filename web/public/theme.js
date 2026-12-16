// Runs before the first paint, so a saved theme never flashes. A file and not inline code, because the CSP forbids inline scripts.
;(() => {
  const dark = matchMedia('(prefers-color-scheme: dark)')
  const apply = () => {
    let saved = null
    try {
      saved = localStorage.getItem('theme')
    } catch {}
    document.documentElement.dataset.theme = saved === 'light' || saved === 'dark' ? saved : dark.matches ? 'dark' : 'light'
  }
  dark.addEventListener('change', apply)
  addEventListener('storage', apply)
  addEventListener('themechange', apply)
  apply()
})()
