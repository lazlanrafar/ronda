<script lang="ts">
  import Icon from './Icon.svelte'
  import Menu from './Menu.svelte'

  const themes = [
    ['system', 'System', 'screen'],
    ['light', 'Light', 'sun'],
    ['dark', 'Dark', 'moon'],
  ] as const
  type Theme = (typeof themes)[number][0]

  function read(): Theme {
    try {
      return themes.find(([key]) => key === localStorage.getItem('theme'))?.[0] ?? 'system'
    } catch {
      return 'system'
    }
  }
  let theme = $state(read())

  function pick(next: Theme) {
    theme = next
    try {
      if (next === 'system') localStorage.removeItem('theme')
      else localStorage.setItem('theme', next)
    } catch {
      // Storage is blocked, so there is nothing to remember the choice in.
    }
    // public/theme.js applies it.
    dispatchEvent(new Event('themechange'))
  }
</script>

<Menu label="Theme, now {theme}" buttonClass="hover:bg-muted grid size-10 place-items-center rounded-lg lg:border" panelClass="right-0 w-44">
  {#snippet button()}<Icon name={themes.find(([key]) => key === theme)![2]} />{/snippet}
  {#each themes as [key, label, icon] (key)}
    <button type="button" role="menuitemradio" aria-checked={theme === key} tabindex="-1" class="menu-item" onclick={() => pick(key)}>
      <Icon name={icon} /><span class="flex-1">{label}</span>{#if theme === key}<Icon name="check" />{/if}
    </button>
  {/each}
</Menu>
