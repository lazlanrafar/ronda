<script lang="ts">
  import { untrack } from 'svelte'
  import { api } from '../api'
  import { changes, rebase } from '../deploy'
  import { projectHref } from '../nav'
  import { EXTERNALS } from '../projects'
  import { go } from '../router.svelte'
  import type { AppSettings, External, ExternalIcon } from '../types'
  import ContainerField from './ContainerField.svelte'
  import Form from './Form.svelte'
  import Modal from './Modal.svelte'
  import SettingsLayout from './SettingsLayout.svelte'

  let { external, server, putExternal, load }: { external: External; server: string; putExternal: (e: External) => void; load: () => Promise<void> } = $props()

  const path = $derived(`/projects/externals/${encodeURIComponent(external.id)}`)
  const saved = $derived({ name: external.name, icon: external.icon as string, container: external.container ?? '' })
  let base = untrack(() => saved)
  let draft = $state(untrack(() => ({ ...saved })))
  const typed = $derived(changes(saved as unknown as AppSettings, { ...draft, name: draft.name.trim(), container: draft.container.trim() } as unknown as AppSettings) as Record<string, string>)
  $effect(() => {
    const next = saved
    untrack(() => {
      draft = rebase($state.snapshot(draft), base, next)
      base = next
    })
  })

  async function save() {
    putExternal(await api<External>('PATCH', path, { ...typed, ...('container' in typed && { container: typed.container || null }) }))
    if ('name' in typed) await load()
  }

  let deleting = $state(false)
  async function remove() {
    await api('DELETE', path)
    await load()
    go(projectHref(external.project_id))
  }
</script>

{#snippet general()}
  <Form run={save} action="Save" done={Object.keys(typed).length ? '' : 'Saved.'} disabled={!Object.keys(typed).length}>
    <div class="grid gap-4">
      <label class="grid gap-1">
        <span>Name</span>
        <input class="input" bind:value={draft.name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength="40" autocomplete="off" autocapitalize="off" spellcheck="false" />
        <span class="text-muted-ink text-xs">References to it are changed too.</span>
      </label>
      <label class="grid gap-1">
        <span>Kind</span>
        <select class="input" bind:value={draft.icon}>{#each Object.keys(EXTERNALS) as ExternalIcon[] as icon (icon)}<option value={icon}>{EXTERNALS[icon].label}</option>{/each}</select>
      </label>
      <ContainerField {server} bind:value={draft.container} />
    </div>
  </Form>
{/snippet}
{#snippet danger()}<div><button class="btn btn-danger" onclick={() => (deleting = true)}>Remove from project</button></div>{/snippet}

<SettingsLayout
  sections={[
    { id: 'general', title: 'General', icon: 'settings', note: 'Temuku never starts, stops or changes this service.', find: 'name kind container state', body: general },
    { id: 'danger', title: 'Danger', icon: 'alert', note: 'Removes the card and its variables. The service itself runs on.', find: 'delete remove', body: danger },
  ]}
/>

{#if deleting}
  <Modal title="Remove {external.name}" onclose={() => (deleting = false)}>
    <Form run={remove} action="Remove from project" danger><p>The card and its {external.env_keys.length} {external.env_keys.length === 1 ? 'variable' : 'variables'} are gone from Temuku. The service itself runs on.</p></Form>
  </Modal>
{/if}
