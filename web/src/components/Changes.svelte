<script lang="ts">
  import { api, message } from '../api'
  import { serviceHref } from '../nav'
  import { countChanges, waiting, whatText } from '../projects'
  import type { Change, Deploy, Project } from '../types'
  import Icon from './Icon.svelte'
  import Menu from './Menu.svelte'
  import Modal from './Modal.svelte'

  let { project, load, replace }: { project: Project; load: () => void; replace: (p: Project) => void } = $props()

  let open = $state(false)
  let busy = $state(false)
  let error = $state('')
  const list = $derived(waiting(project))
  const count = $derived(countChanges(list))
  // Nothing to go back to before the first deploy.
  const deployed = $derived(list.filter((w) => w.app.current).map((w) => w.app.id))
  const path = $derived(`/projects/${encodeURIComponent(project.id)}`)
  const label = $derived(`${count} ${count === 1 ? 'change' : 'changes'}`)

  async function run(what: () => Promise<unknown>) {
    if (busy) return
    busy = true
    error = ''
    try {
      await what()
    } catch (e) {
      error = message(e)
    } finally {
      busy = false
    }
  }
  const apply = () =>
    run(async () => {
      await api<Deploy[]>('POST', `${path}/apply`, {})
      open = false
      load()
    })
  const discard = (apps: string[]) => run(async () => replace(await api<Project>('POST', `${path}/discard`, { apps })))

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' || !e.shiftKey || e.defaultPrevented || !list.length) return
    // Shift and Enter means something else while somebody types or in another dialog.
    if ((e.target as Element).closest('input, textarea, select, button, a, dialog')) return
    e.preventDefault()
    apply()
  }
  const NAMES = { added: 'added', changed: 'changed', removed: 'removed' }
  const secret = (c: Change) => /^(env|file):/.test(c.what)
</script>

<svelte:window {onkeydown} />

{#snippet value(c: Change, text: string | null, side: 'before' | 'after')}
  {#if text !== null}<span class="break-all {side === 'after' ? 'text-ok' : ''} {text.startsWith('${') ? 'font-mono text-xs' : ''}">{text}</span>
  {:else if (side === 'before' && c.how === 'added') || (side === 'after' && c.how === 'removed')}<span class="text-muted-ink">{side === 'after' ? 'Removed' : 'None'}</span>
  {:else if secret(c)}<span class={side === 'after' ? 'text-ok' : 'text-muted-ink'} aria-label="Hidden value">*******</span>
  {:else}<span class="text-muted-ink">None</span>{/if}
{/snippet}

{#if list.length}
  <div class="bg-card pointer-events-auto max-w-full min-w-0 rounded-xl! border p-1.5 shadow-lg" role="region" aria-label="Changes that wait">
    <div class="flex items-center gap-1">
    <span class="px-2 text-sm max-sm:text-xs">Apply {label}</span>
    <button class="btn" onclick={() => ((open = true), (error = ''))}>Details</button>
    <button class="btn btn-primary" disabled={busy} onclick={apply} aria-keyshortcuts="Shift+Enter">Deploy <kbd class="text-xs opacity-80 max-sm:hidden" aria-hidden="true">⇧ Enter</kbd></button>
    {#if deployed.length}
      <Menu label="More for these changes" buttonClass="hover:bg-muted grid size-10 place-items-center rounded-md lg:size-8" panelClass="right-0 w-56">
        {#snippet button()}<Icon name="more" />{/snippet}
        <button type="button" role="menuitem" tabindex="-1" class="menu-item text-bad" onclick={() => discard(deployed)}>Discard all changes</button>
      </Menu>
    {/if}
    </div>
    {#if error && !open}<p role="alert" class="alert max-w-sm px-2.5 pt-1.5 pb-1 text-xs break-words">{error}</p>{/if}
  </div>
{/if}

{#if open && list.length}
  <Modal title="{label} to apply" onclose={() => (open = false)}>
    <div class="grid gap-3">
      {#each list as { app, changes } (app.id)}
        {@const fresh = !app.current}
        <details open class="group min-w-0 border">
          <summary class="flex min-h-12 list-none flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2 [&::-webkit-details-marker]:hidden">
            <span class="group-open:rotate-90"><Icon name="right" /></span>
            <span class="min-w-0 flex-1"><strong class="font-medium break-words">{app.name}</strong> <span class="text-muted-ink">will be {fresh ? 'added' : 'updated'}</span></span>
            <span class="text-muted-ink text-xs">{countChanges([{ changes }])} {countChanges([{ changes }]) === 1 ? 'change' : 'changes'}</span>
            {#if !fresh}<button type="button" class="btn" disabled={busy} aria-label="Discard the changes of {app.name}" onclick={(e) => (e.preventDefault(), discard([app.id]))}>Discard</button>{/if}
          </summary>
          <div class="border-t px-4 py-1">
            <table class="w-full table-fixed text-left text-sm max-sm:text-xs">
              <thead class="text-muted-ink text-xs"><tr class="border-b"><th class="py-2 font-medium" scope="col">Change</th><th class="py-2 font-medium" scope="col">Current value</th><th class="py-2 font-medium" scope="col">New value</th></tr></thead>
              <tbody>
                {#each changes as c (c.what)}
                  <tr class="border-b align-top last:border-0">
                    <th scope="row" class="py-2.5 pr-3 font-normal break-all {c.what.startsWith('env:') ? 'font-mono text-xs' : ''}">{whatText(c.what)}<span class="sr-only">, {NAMES[c.how]}</span></th>
                    {#if c.what === 'new'}
                      <td class="text-muted-ink py-2.5 pr-3">None</td><td class="text-ok py-2.5 break-all">{app.image}{app.config?.tag ? `:${app.config.tag}` : ''}</td>
                    {:else}
                      <td class="py-2.5 pr-3">{@render value(c, c.before, 'before')}</td><td class="py-2.5">{@render value(c, c.after, 'after')}{#if c.after !== null && c.after === c.before}<span class="text-muted-ink block text-xs">Its value changed</span>{/if}</td>
                    {/if}
                  </tr>
                {:else}
                  <tr><td colspan="3" class="text-muted-ink py-2.5">A value that it uses from another service changed.</td></tr>
                {/each}
              </tbody>
            </table>
            {#if !app.config?.tag}<p class="text-warn border-t py-2.5 text-xs">No version is chosen. <a class="link" href="{serviceHref(project.id, app.id)}?tab=settings">Choose a tag</a></p>{/if}
          </div>
        </details>
      {/each}
      {#if error}<p role="alert" class="alert">{error}</p>{/if}
      <div class="flex flex-wrap items-center justify-between gap-3 pt-2">
        <p class="text-muted-ink min-w-0 text-xs break-words">{list.map((w) => w.app.name).join(', ')} {list.length === 1 ? 'gets' : 'get'} a new deploy.</p>
        <button class="btn btn-primary" disabled={busy} onclick={apply}><Icon name="check" />Deploy changes</button>
      </div>
    </div>
  </Modal>
{/if}
