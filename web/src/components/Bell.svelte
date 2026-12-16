<script lang="ts">
  import { mutedText, MUTES } from '../alerts'
  import { message } from '../api'
  import { openAlerts, serverHref } from '../nav'
  import { isAdmin, muteServer, store } from '../store.svelte'
  import type { ServerSummary } from '../types'
  import Icon from './Icon.svelte'
  import Menu from './Menu.svelte'

  let { current }: { current: ServerSummary | undefined } = $props()
  const alerts = $derived(openAlerts(store.servers ?? []))
  const muted = $derived(mutedText(current?.muted_until, store.now))

  const mute = (minutes: number) => muteServer(current!.id, minutes).catch((e) => (store.error = message(e)))
</script>

<Menu
  label={alerts.length === 1 ? '1 open alert' : `${alerts.length} open alerts`}
  buttonClass="hover:bg-muted relative grid size-10 place-items-center rounded-lg lg:border"
  panelClass="right-0 w-80 max-sm:fixed max-sm:inset-x-3 max-sm:w-auto"
>
  {#snippet button()}
    <Icon name={muted ? 'mute' : 'bell'} />
    {#if alerts.length}
      <span class="bg-bad text-bg absolute -top-0.5 right-0 grid h-4 min-w-4 place-items-center rounded-full px-1 font-sans text-[10px] font-semibold lg:-top-1 lg:-right-1">{alerts.length}</span>
    {/if}
  {/snippet}
  {#each alerts as a, i (i)}
    <a href={serverHref(a.id, 'alerts')} role="menuitem" tabindex="-1" class="menu-item py-1.5" data-name={a.name}>
      <span class="text-bad"><Icon name="alert" /></span>
      <span class="grid min-w-0">
        <span class="truncate" title={a.name}>{a.name}</span>
        <span class="text-muted-ink text-xs break-words">{a.text}</span>
      </span>
    </a>
  {:else}
    <p role="none" class="text-muted-ink px-2 py-2 text-sm">No open alerts.</p>
  {/each}
  {#snippet bottom()}
    <a href={current ? serverHref(current.id, 'alerts') : '/alerts'} role="menuitem" tabindex="-1" class="menu-item"><Icon name="log" />{current ? 'Alerts of this server' : 'All alerts'}</a>
    {#if current && (isAdmin() || muted)}
      <p role="none" class="mt-1 truncate border-t px-2 pt-2.5 pb-1 text-xs {muted ? 'text-warn' : 'text-muted-ink'}" title={current.name}>{muted || 'Mute messages'}, {current.name}</p>
    {/if}
    {#if !isAdmin()}
      <!-- Only an admin can mute. -->
    {:else if current}
      <div role="none" class="flex">
        {#each MUTES as [minutes, label] (minutes)}
          <button type="button" role="menuitem" tabindex="-1" class="menu-item justify-center px-0! text-xs!" aria-label="Mute {current.name} for {label}" onclick={() => mute(minutes)}>{label}</button>
        {/each}
      </div>
      {#if muted}<button type="button" role="menuitem" tabindex="-1" class="menu-item" onclick={() => mute(0)}><Icon name="bell" />End the mute now</button>{/if}
    {:else}
      <a href="/settings" role="menuitem" tabindex="-1" class="menu-item"><Icon name="mute" />Mute every server</a>
    {/if}
  {/snippet}
</Menu>
