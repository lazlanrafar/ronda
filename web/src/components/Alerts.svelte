<script lang="ts">
  import { openAlerts, serverHref } from '../nav'
  import { store } from '../store.svelte'
  import Icon from './Icon.svelte'
  import Menu from './Menu.svelte'

  const alerts = $derived(openAlerts(store.servers ?? []))
</script>

<Menu
  label={alerts.length === 1 ? '1 open alert' : `${alerts.length} open alerts`}
  buttonClass="hover:bg-muted relative grid size-10 place-items-center rounded-lg lg:border"
  panelClass="right-0 w-80 max-sm:fixed max-sm:inset-x-3 max-sm:w-auto"
>
  {#snippet button()}
    <Icon name="bell" />
    {#if alerts.length}
      <span class="bg-bad text-bg absolute -top-0.5 right-0 grid h-4 min-w-4 place-items-center rounded-full px-1 font-sans text-[10px] font-semibold lg:-top-1 lg:-right-1">{alerts.length}</span>
    {/if}
  {/snippet}
  {#each alerts as a, i (i)}
    <a href={serverHref(a.id)} role="menuitem" tabindex="-1" class="menu-item py-1.5" data-name={a.name}>
      <span class="text-bad"><Icon name="alert" /></span>
      <span class="grid min-w-0">
        <span class="truncate" title={a.name}>{a.name}</span>
        <span class="text-muted-ink text-xs">{a.text}</span>
      </span>
    </a>
  {:else}
    <p role="none" class="text-muted-ink px-2 py-2 text-sm">No open alerts.</p>
  {/each}
</Menu>
