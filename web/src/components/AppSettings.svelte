<script lang="ts">
  import { untrack } from 'svelte'
  import { api } from '../api'
  import { changes, fromDraft, settingsOf, toDraft } from '../deploy'
  import type { AppConfig, DeployApp } from '../types'
  import AppFields from './AppFields.svelte'
  import Card from './Card.svelte'
  import Form from './Form.svelte'

  let { app, config, put }: { app: DeployApp; config: AppConfig; put: (app: DeployApp) => void } = $props()

  let base = $state.raw(untrack(() => settingsOf(config)))
  let draft = $state(untrack(() => toDraft(base)))
  const changed = $derived(changes(base, fromDraft(draft)))
  const dirty = $derived(Object.keys(changed).length > 0)

  // Somebody else changed the settings: show that, but only while nothing is typed here.
  $effect(() => {
    const now = settingsOf(config)
    untrack(() => {
      if (!dirty && Object.keys(changes(base, now)).length) reset(now)
    })
  })

  function reset(settings: typeof base) {
    base = settings
    draft = toDraft(settings)
  }

  async function save() {
    const next = await api<DeployApp>('PATCH', `/deploy/apps/${encodeURIComponent(app.id)}`, changed)
    if (next.config) reset(settingsOf(next.config))
    put(next)
  }
</script>

<Card icon="settings" title="Settings" note="Saving changes nothing that runs. The next deploy uses it.">
  <Form run={save} action="Save settings" done={dirty ? '' : 'Saved. Used from the next deploy.'} disabled={!dirty}>
    <div class="grid max-w-3xl gap-4"><AppFields bind:draft open /></div>
    {#snippet extra()}{#if dirty}<button type="button" class="btn" onclick={() => reset(base)}>Undo changes</button>{/if}{/snippet}
  </Form>
</Card>
