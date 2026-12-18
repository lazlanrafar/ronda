<script lang="ts">
  import { api, message } from '../../../api'
  import { copySecret } from '../../../copy'
  import { allowed, isBusy } from '../../../deploy'
  import { serverHref } from '../../../nav'
  import { MANAGED, tunnel } from '../../../projects'
  import { store } from '../../../store.svelte'
  import type { AppConfig, Deploy, DeployApp, DeployOverview, Project } from '../../../types'
  import Button from '../../atoms/button.svelte'
  import Icon from '../../atoms/icon.svelte'
  import CopyLine from '../../molecules/copy-line.svelte'
  import Form from '../../molecules/form.svelte'
  import Modal from '../../molecules/modal.svelte'
  import ServiceTenants from './service-tenants.svelte'

  /** How to reach a database that Temuku runs, for an app with `managed`. Only for admins: the hub refuses the rest anyway. */
  type Props = { app: DeployApp; config: AppConfig; project: Project; put: (app: DeployApp) => void }
  let { app, config, project, put }: Props = $props()

  const kind = $derived(app.managed!)
  const m = $derived(MANAGED[kind])
  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}`)
  const main = $derived(m.keys.at(-1)!)
  const local = $derived(m.port + 10000)
  const server = $derived(store.servers?.find((s) => s.id === app.server_id)?.name ?? '')
  const ssh = $derived(config.address ? tunnel(kind, config.address, server) : null)
  const major = $derived(config.tag?.match(/^\d+/)?.[0])
  const digest = $derived(app.current?.digest?.replace(/^sha256:/, '').slice(0, 12))

  // Only for the warning below, so a failure stays quiet.
  let images = $state.raw<string[] | null>(null)
  $effect(() => {
    api<DeployOverview>('GET', `/servers/${encodeURIComponent(app.server_id)}/deploy`).then(
      (o) => (images = o.deployer?.images ?? null),
      () => {},
    )
  })

  let note = $state('')
  async function copyPassword() {
    try {
      note = await copySecret(() => api<{ env: Record<string, string> }>('GET', `${path}/env`).then((r) => r.env[m.password] ?? Promise.reject(new Error('The hub has no password for it yet.'))))
    } catch (e) {
      note = message(e)
    }
  }

  const started = (latest: Deploy | null) => {
    // The events may have been faster than this answer.
    if (latest && app.latest?.id !== latest.id) put({ ...app, latest })
  }
  let asking = $state<'password' | 'update' | null>(null)
  let users = $state.raw<string[] | null>(null)
  async function regenerate() {
    const r = await api<{ deploy: Deploy | null; users: string[] }>('POST', `${path}/password`)
    started(r.deploy)
    users = r.users
    asking = null
  }
  async function update() {
    started(await api<Deploy>('POST', `${path}/deploys`, { tag: config.tag }))
    asking = null
  }
</script>

{#snippet row(label: string, value: string)}
  <dt class="text-muted-ink">{label}</dt>
  <dd class="min-w-0 break-all"><code>{value}</code></dd>
{/snippet}

{#if images && !allowed(app.image, images)}
  <div class="text-warn flex gap-2 text-xs">
    <Icon name="alert" />
    <p class="min-w-0 break-words">
      This server does not allow its image, so its deploys fail. Add <code>{app.image}</code> to TEMUKU_IMAGES on the server.
      <a class="text-ink underline" href={serverHref(app.server_id, 'deploy')}>The Deploy page has the command.</a>
    </p>
  </div>
{/if}

<section class="grid min-w-0 gap-3">
  <h3 class="font-medium">Connection</h3>
  <dl class="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-6 gap-y-2">
    {@render row('User', m.user)}
    <dt class="text-muted-ink">Password</dt>
    <dd class="flex flex-wrap items-center gap-3">
      <span aria-hidden="true">••••••••••••</span><span class="sr-only">Hidden</span>
      <Button size="sm" onclick={copyPassword}>Copy</Button>
      <Button size="sm" variant="ghost" onclick={() => (asking = 'password')}>New password</Button>
      <span role="status" class="text-muted-ink text-xs">{note}</span>
    </dd>
    {#if m.database}{@render row('Database', m.database)}{/if}
    {@render row('Host', app.slug)}
    {@render row('Port', String(m.port))}
  </dl>
  <p class="text-muted-ink text-xs">Reachable only inside the Docker network of the server. No port is open to the internet.</p>
  {#if users}
    <p role="status" class="text-xs">{users.length ? `New password made. These use it and wait for Apply: ${users.join(', ')}.` : 'New password made. No other service uses it.'}</p>
  {/if}
</section>

<section class="grid min-w-0 gap-2 border-t pt-6">
  <h3 class="font-medium">Use it in an app</h3>
  <p class="text-muted-ink text-xs">Put these in the variables of an app. The hub fills in the values when it deploys, so nobody copies the password.</p>
  <CopyLine text={`\${${app.name}.${main}}`} label="reference to {main}" />
  <p class="text-muted-ink text-xs break-words">Or one part: {#each m.keys.slice(0, -1) as key, i (key)}{i ? ', ' : ''}<code class="text-ink">{`\${${app.name}.${key}}`}</code>{/each}.</p>
  {#if project.is_shared}<p class="text-muted-ink text-xs break-words">From another project of this server: <code class="text-ink">{`\${${project.name}.${app.name}.${main}}`}</code>.</p>{/if}
</section>

{#if project.is_shared}<ServiceTenants {app} {project} />{/if}

<section class="grid min-w-0 gap-2 border-t pt-6">
  <h3 class="font-medium">Connect from your computer</h3>
  {#if !ssh}
    <p class="text-muted-ink text-xs">It has to run first: the command needs the address of its container.</p>
  {:else}
    <p class="text-muted-ink text-xs">An SSH tunnel, so no port opens on the server. Replace <code>you@{ssh.split('@')[1]}</code> with how you reach the server over SSH.</p>
    <CopyLine text={ssh} label="SSH tunnel command" />
    <p class="text-muted-ink text-xs">Keep it running. Then, in another terminal:</p>
    {#if kind === 'postgres'}
      <CopyLine text={`psql "postgres://${m.user}:PASSWORD@127.0.0.1:${local}/${m.database}"`} label="psql command" />
      <p class="text-muted-ink text-xs">Replace PASSWORD with the copied one. TablePlus or DBeaver: host 127.0.0.1, port {local}, user {m.user}, database {m.database}.</p>
    {:else}
      <CopyLine text={`redis-cli -p ${local} --askpass`} label="redis-cli command" />
      <p class="text-muted-ink text-xs">It asks for the copied password. TablePlus or Redis Insight: host 127.0.0.1, port {local}.</p>
    {/if}
    <p class="text-muted-ink text-xs">The address changes when the container is replaced, so copy the command again after a deploy.</p>
  {/if}
</section>

<section class="grid min-w-0 gap-2 border-t pt-6">
  <h3 class="font-medium">Version</h3>
  <p class="break-all"><code>{app.image}:{config.tag ?? 'none'}</code>{#if digest}<span class="text-muted-ink">, image {digest}</span>{/if}</p>
  <p class="text-muted-ink text-xs">Update gets the newest image of this tag{major ? `, which stays on ${major}.x` : ''}. The data stays.</p>
  <div><Button disabled={!config.tag || isBusy(app.latest)} onclick={() => (asking = 'update')}>Update</Button></div>
</section>

{#if asking === 'password'}
  <Modal title="New password for {app.name}" onclose={() => (asking = null)}>
    <Form run={regenerate} action="Make a new password" danger>
      <p>{app.name} restarts with the new password. The apps that use it keep the old one until their changes are applied, so they cannot connect until then.</p>
    </Form>
  </Modal>
{:else if asking === 'update'}
  <Modal title="Update {app.name}" onclose={() => (asking = null)}>
    <Form run={update} action="Update">
      <p>{app.name} restarts on the newest image of <code>{config.tag}</code>{major ? `, still ${major}.x` : ''}. The data stays. When nothing newer exists, nothing changes.</p>
    </Form>
  </Modal>
{/if}
