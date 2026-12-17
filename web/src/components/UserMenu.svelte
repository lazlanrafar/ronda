<script lang="ts">
  import { route } from '../router.svelte'
  import { isAdmin, store } from '../store.svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import Menu from './Menu.svelte'

  /** small: only the letter, for a narrow rail. */
  let { logout, small = false }: { logout: () => void; small?: boolean } = $props()
</script>

{#snippet choice(href: string, label: string, icon: IconName)}
  <a {href} role="menuitem" tabindex="-1" class="menu-item" aria-current={route.current.path === href ? 'page' : undefined}><Icon name={icon} />{label}</a>
{/snippet}

{#if store.me?.user}
  {@const { username, role } = store.me.user}
  <!-- Beside the side bar, or above the card where there is no room. -->
  <Menu
    hover
    label="Account menu of {username}"
    buttonClass="hover:bg-muted aria-expanded:bg-muted flex items-center rounded-md text-left {small ? 'size-10 justify-center' : 'w-full min-w-0 gap-2.5 p-2'}"
    panelClass="bottom-full mb-1.5 lg:right-auto lg:bottom-0 lg:left-full lg:mb-0 lg:ml-3 lg:w-56 {small ? 'right-0 w-56' : 'inset-x-0'}"
  >
    {#snippet button()}
      <span class="bg-primary text-on-primary grid size-8 shrink-0 place-items-center rounded-md text-sm font-medium uppercase">{username[0]}</span>
      {#if !small}
        <span class="min-w-0 flex-1">
          <span class="block truncate text-sm font-medium" title={username}>{username}</span>
          <span class="text-muted-ink block text-xs">{role === 'admin' ? 'Admin' : 'Viewer'}</span>
        </span>
        <span class="text-muted-ink"><Icon name="updown" /></span>
      {/if}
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
      <p class="text-muted-ink px-2 pt-1.5 pb-1 text-xs">Temuku {store.me?.version}</p>
    {/snippet}
  </Menu>
{/if}
