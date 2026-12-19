/** A step of connecting GitHub that the page finishes when GitHub sends the owner back to the hub settings. */
export type GithubReturn = { step: 'created'; code: string; state: string } | { step: 'installed'; installation_id: number }

/** The step named by the address GitHub sent the owner back to, or null when it is none or cannot be read. */
export function githubReturn(search: string): GithubReturn | null {
  // A second "?" may come when GitHub adds its values to an address that has a query already.
  const query = new URLSearchParams(search.replace(/^\?/, '').replaceAll('?', '&'))
  const [code, state, id] = [query.get('code'), query.get('state'), query.get('installation_id')]
  switch (query.get('github')) {
    case 'created':
      return code && state ? { step: 'created', code, state } : null
    case 'installed':
      return id && /^[1-9]\d{0,14}$/.test(id) ? { step: 'installed', installation_id: Number(id) } : null
  }
  return null
}

/** Where the owner installs the App, or changes which repositories it reaches. */
export const installUrl = (slug: string) => `https://github.com/apps/${encodeURIComponent(slug)}/installations/new`

/** GitHub takes the manifest of a new App only as a form posted from the browser. */
export function postManifest(url: string, manifest: string) {
  const form = Object.assign(document.createElement('form'), { method: 'post', action: url })
  form.append(Object.assign(document.createElement('input'), { type: 'hidden', name: 'manifest', value: manifest }))
  document.body.append(form)
  form.submit()
}
