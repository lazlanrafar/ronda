<script lang="ts">
  import { api, message } from '../../../api'
  import type { DeployApp, Project, Tenant } from '../../../types'
  import Button from '../../atoms/button.svelte'
  import Icon from '../../atoms/icon.svelte'
  import Input from '../../atoms/input.svelte'
  import Form from '../../molecules/form.svelte'
  import Modal from '../../molecules/modal.svelte'

  /** What a database of a shared project keeps for each other project that uses it. Only for admins. */
  type Props = { app: DeployApp; project: Project }
  let { app, project }: Props = $props()

  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}/tenants`)
  let tenants = $state.raw<Tenant[] | null>(null)
  let failed = $state('')
  const load = () =>
    api<Tenant[]>('GET', path).then(
      (t) => ((tenants = t), (failed = '')),
      (e) => (failed = message(e)),
    )
  $effect(() => {
    load()
  })

  let asking = $state<{ tenant: Tenant; drop: boolean } | null>(null)
  let confirm = $state('')
  let users = $state.raw<string[] | null>(null)
  const close = () => ((asking = null), (confirm = ''))
  async function regenerate(t: Tenant) {
    users = (await api<{ users: string[] }>('POST', `${path}/${encodeURIComponent(t.id)}/password`)).users
    close()
  }
  async function drop(t: Tenant) {
    await api('DELETE', `${path}/${encodeURIComponent(t.id)}`, { name: confirm })
    close()
    await load()
  }
</script>

<section class="grid min-w-0 gap-2 border-t pt-6">
  <h3 class="font-medium">Other projects</h3>
  {#if app.managed === 'postgres'}
    <p class="text-muted-ink text-xs break-words">
      Each project that uses it gets a database and a user of its own when it is applied, never those of {project.name}. A read only user:
      <code class="text-ink">{`\${${project.name}.${app.name}.DATABASE_READ_URL}`}</code>.
    </p>
  {:else}
    <p class="text-muted-ink text-xs">Each project that uses it gets a database number of its own, 1 to 15, with the same password.</p>
  {/if}
  {#if failed}
    <p role="alert" class="text-bad text-xs">{failed}</p>
  {:else if tenants?.length === 0}
    <p class="text-muted-ink text-xs">No other project uses it yet.</p>
  {:else if tenants}
    <ul class="grid gap-2">
      {#each tenants as t (t.id)}
        <li class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <code class="break-all">{t.name ?? `database ${t.redis}`}</code>
          <span class="text-muted-ink text-xs">{t.project ? `of ${t.project}${t.ready ? '' : ', waits for Apply'}` : 'left over, no project uses it'}</span>
          {#if t.name && t.project}
            <Button size="sm" variant="ghost" onclick={() => (asking = { tenant: t, drop: false })}>New password</Button>
          {:else if t.name}
            <Button size="sm" variant="ghost" onclick={() => (asking = { tenant: t, drop: true })}>Drop</Button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if users}
    <p role="status" class="text-xs">{users.length ? `New passwords made. These wait for Apply: ${users.join(', ')}.` : 'New passwords made.'}</p>
  {/if}
</section>

{#if asking?.drop}
  {@const t = asking.tenant}
  <Modal title="Drop {t.name}" onclose={close}>
    <Form run={() => drop(t)} action="Drop database" danger disabled={confirm !== t.name}>
      <p class="caution"><Icon name="alert" /><span>The database {t.name} and its users are dropped with all their data, for good. Nobody can bring them back.</span></p>
      <label class="grid gap-1">
        <span>Type <strong class="break-all">{t.name}</strong> to confirm</span>
        <Input bind:value={confirm} autocomplete="off" autocapitalize="off" spellcheck="false" />
      </label>
    </Form>
  </Modal>
{:else if asking}
  {@const t = asking.tenant}
  <Modal title="New passwords for {t.name}" onclose={close}>
    <Form run={() => regenerate(t)} action="Make new passwords" danger>
      <p>{app.name} takes them at once, without a restart. The apps of {t.project} keep the old ones until their changes are applied, so they cannot connect until then.</p>
    </Form>
  </Modal>
{/if}
