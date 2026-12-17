<script lang="ts">
  import { route } from '../../router.svelte'
  import { isAdmin, store } from '../../store.svelte'
  import Icon, { type IconName } from '../atoms/icon.svelte'
  import Menu from './menu.svelte'

  let { logout }: { logout: () => void } = $props()
</script>

{#snippet choice(href: string, label: string, icon: IconName)}
  <a {href} role="menuitem" tabindex="-1" class="menu-item" aria-current={route.current.path === href ? 'page' : undefined}><Icon name={icon} />{label}</a>
{/snippet}

{#if store.me?.user}
  {@const { username, role } = store.me.user}
  <!-- At the right end of the top bar: a round letter, the menu opens below it. -->
  <Menu label="Account menu of {username}" variant="icon" panelClass="top-full right-0 mt-1.5 w-56">
    {#snippet button()}
      <span class="bg-primary text-on-primary grid size-7 place-items-center rounded-full text-xs font-medium uppercase">{username[0]}</span>
    {/snippet}
    {#snippet top()}
      <p class="border-b px-3 py-2">
        <span class="block truncate text-sm font-medium" title={username}>{username}</span>
        <span class="text-muted-ink block text-xs">{role === 'admin' ? 'Admin' : 'Viewer'}</span>
      </p>
    {/snippet}
    {@render choice('/account', 'Your account', 'user')}
    {#if store.agents}{@render choice('/agents', 'AI agents', 'agent')}{/if}
    {#if isAdmin()}
      {@render choice('/users', 'Users', 'users')}
      {@render choice('/groups', 'Groups', 'project')}
      {@render choice('/settings', 'Hub settings', 'settings')}
    {/if}
    {#snippet bottom()}
      <button type="button" role="menuitem" tabindex="-1" class="menu-item" onclick={logout}><Icon name="logout" />Log out</button>
    {/snippet}
  </Menu>
{/if}
