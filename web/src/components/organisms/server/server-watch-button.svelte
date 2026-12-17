<script lang="ts">
  import type { WatchedApp } from '../../../types'
  import { isAdmin } from '../../../store.svelte'
  import Badge from '../../atoms/badge.svelte'
  import Icon from '../../atoms/icon.svelte'

  let { app, busy, toggle }: { app: WatchedApp; busy: boolean; toggle: (app: WatchedApp) => void } = $props()
</script>

{#if isAdmin()}
<button
  type="button"
  role="switch"
  aria-checked={app.watched}
  aria-label="Watch {app.label}"
  title={app.watched ? 'Watched. Select to stop.' : 'Not watched. Select to watch.'}
  disabled={busy}
  class="inline-flex min-h-10 min-w-10 items-center justify-center gap-1.5 border text-xs font-medium disabled:opacity-50 sm:w-24 lg:min-h-8 {app.watched ? 'bg-primary/10 text-primary border-primary/30' : 'bg-card text-muted-ink hover:bg-muted'}"
  onclick={() => toggle(app)}
>
  <Icon name={app.watched ? 'watch' : 'unwatch'} /><span class="max-sm:sr-only">{app.watched ? 'Watched' : 'Watch'}</span>
</button>
{:else if app.watched}
  <Badge><Icon name="watch" /><span class="max-sm:sr-only">Watched</span></Badge>
{/if}
