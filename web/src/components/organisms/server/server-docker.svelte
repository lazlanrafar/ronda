<script lang="ts">
  import { api, message } from '../../../api'
  import { allowed, LOGIN, loginCommand, registryOf, RESTART, setting, widened } from '../../../deploy'
  import { bytes } from '../../../format'
  import type { DeployApp, DeployerDocker, DeployOverview } from '../../../types'
  import Button from '../../atoms/button.svelte'
  import Icon from '../../atoms/icon.svelte'
  import Card from '../../molecules/card.svelte'
  import CopyLine from '../../molecules/copy-line.svelte'

  type Props = { path: string; deployer: NonNullable<DeployOverview['deployer']>; apps: DeployApp[] }
  let { path, deployer, apps }: Props = $props()

  let docker = $state.raw<DeployerDocker | null>(null)
  let error = $state('')
  let note = $state('')
  const ready = $derived(deployer.connected && !deployer.outdated)
  const refused = $derived(deployer.images.length ? apps.filter((a) => !allowed(a.image, deployer.images)) : apps)
  const images = $derived(setting('TEMUKU_IMAGES', widened(deployer.images, apps)))
  const unused = $derived(docker?.unused)
  const weekly = $derived(docker && setting('TEMUKU_CLEANUP', docker.weekly_cleanup ? 'off' : 'weekly'))
  const using = (registry: string) => apps.filter((a) => registryOf(a.image) === registry).map((a) => a.name).join(', ')

  // Asked when the page opens or the apps change: the logins can change on the server at any time.
  $effect(() => {
    void apps.length
    if (!ready) return
    api<DeployerDocker>('GET', `${path}/deploy/docker`).then(
      (d) => ([docker, error] = [d, '']),
      (e) => (error = message(e)),
    )
  })

  async function clean() {
    const before = unused?.bytes ?? 0
    try {
      docker = await api<DeployerDocker>('POST', `${path}/deploy/cleanup`)
      const left = docker.unused?.images || docker.unused?.containers
      note = left ? 'Done. What is left is in use or Docker refused it; the deployer tries again after the next job.' : `Done. Up to ${bytes(Math.max(0, before - (docker.unused?.bytes ?? 0)))} freed.`
    } catch (e) {
      note = message(e)
    }
  }
</script>

{#snippet warn(text: string)}
  <p class="text-warn flex gap-2 text-xs"><Icon name="alert" /><span>{text}</span></p>
{/snippet}

<Card icon="lock" title="Server settings" note="Kept on the server, in /etc/temuku/deployer.env and the logins of root. The hub reads them and cannot change them.">
  <div class="grid gap-6">
    <section class="grid min-w-0 gap-2">
      <h3 class="font-medium">Images it may run</h3>
      <p class="break-words">{deployer.images.join(', ') || 'unknown until it connects, or none'}</p>
      {#each refused as app (app.id)}{@render warn(`The list refuses ${app.name} (${app.image}). Its deploys fail until the image is allowed.`)}{/each}
      {#if images}
        <p class="text-muted-ink text-xs">{refused.length ? 'To allow the images of these apps too, run on the server:' : 'To change the list, edit this command and run it on the server:'}</p>
        <CopyLine text={images} label="command that sets TEMUKU_IMAGES" />
      {/if}
    </section>

    <section class="grid min-w-0 gap-2">
      <h3 class="font-medium">Registry logins</h3>
      {#if !ready}
        <p class="text-muted-ink text-xs">Shown while the deployer is connected and up to date.</p>
      {:else if error}
        <p role="alert" class="text-bad text-xs">{error}</p>
      {:else if !docker}
        <p class="text-muted-ink text-xs" role="status">Asking the deployer.</p>
      {:else if !docker.logins.length}
        <p class="text-muted-ink text-xs">No app uses a registry yet.</p>
      {:else}
        <p class="text-muted-ink text-xs">The hub only learns whether a login exists. Add one over SSH, as root and without a credential helper.</p>
        <ul class="grid gap-3">
          {#each docker.logins as l (l.registry)}
            {@const command = l.login === 'present' ? null : loginCommand(l.registry)}
            <li class="grid min-w-0 gap-1">
              <p class="flex flex-wrap gap-x-3"><span class="font-medium">{l.registry}</span><span class="text-muted-ink text-xs">used by {using(l.registry)}</span></p>
              {#if l.login === 'present'}<p class="text-xs">{LOGIN.present}</p>{:else}{@render warn(LOGIN[l.login])}{/if}
              {#if command}<CopyLine text={command} label="docker login for {l.registry}" />{/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if docker}
      <section class="grid min-w-0 gap-2">
        <h3 class="font-medium">Traefik</h3>
        <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs">
          <dt><code>TEMUKU_ENTRYPOINTS</code></dt><dd class="break-words">{docker.entrypoints.join(',')}</dd>
          <dt><code>TEMUKU_CERT_RESOLVER</code></dt><dd class="break-words">{docker.cert_resolver || 'none: no certificates are asked for'}</dd>
          <dt><code>TEMUKU_WILDCARD_RESOLVER</code></dt><dd class="break-words">{docker.wildcard_resolver || 'none: wildcard domains are refused'}</dd>
        </dl>
        <p class="text-muted-ink text-xs">Change them in /etc/temuku/deployer.env, then restart the deployer:</p>
        <CopyLine text={RESTART} label="restart command" />
      </section>
    {/if}
  </div>
</Card>

{#if docker}
  <Card icon="container" title="Docker cleanup" note="Only images and containers that the deployer made. Never a volume, never the images of the current version and the 4 before it of any app, never something of another tool.">
    <div class="grid gap-3">
      {#if !unused}
        <p class="text-muted-ink">Docker or the state of an app could not be read. Nothing is removed while that is so.</p>
      {:else if unused.images || unused.containers}
        <p>{unused.images} {unused.images === 1 ? 'image' : 'images'} (up to {bytes(unused.bytes)}) and {unused.containers} {unused.containers === 1 ? 'container' : 'containers'} of failed versions are no longer needed.</p>
      {:else}
        <p>Nothing to remove.</p>
      {/if}
      <div class="flex flex-wrap items-center gap-3">
        <Button disabled={!unused || !(unused.images || unused.containers)} onclick={clean}>Clean up now</Button>
        {#if note}<p role="status" class="text-muted-ink text-xs">{note}</p>{/if}
      </div>
      <p class="border-t pt-3 text-xs">Weekly cleanup, Sundays at 03:00 UTC: <strong>{docker.weekly_cleanup ? 'on' : 'off'}</strong>. To turn it {docker.weekly_cleanup ? 'off' : 'on'}, run on the server:</p>
      {#if weekly}<CopyLine text={weekly} label="command for the weekly cleanup" />{/if}
    </div>
  </Card>
{/if}
