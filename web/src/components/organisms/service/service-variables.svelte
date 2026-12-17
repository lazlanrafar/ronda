<script lang="ts">
  import { tick } from 'svelte'
  import { message } from '../../../api'
  import { tooBig } from '../../../deploy'
  import { parseEnv } from '../../../dotenv'
  import type { Offer } from '../../../projects'
  import type { Change, Ref } from '../../../types'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'
  import Textarea from '../../atoms/textarea.svelte'
  import Form from '../../molecules/form.svelte'
  import Icon from '../../atoms/icon.svelte'
  import Menu from '../../molecules/menu.svelte'
  import Modal from '../../molecules/modal.svelte'
  import ServiceReferenceInput from './service-reference-input.svelte'

  type Props = {
    /** For the heading: "3 Service variables". */
    of: string
    /** How other services write these: `${name.KEY}`. */
    name: string
    keys: string[]
    refs: Ref[]
    changes?: Change[]
    offers: Offer[]
    /** Names that every app offers by itself. */
    given?: string[]
    /** Suggests to use a database of the project. */
    connect?: boolean
    save: (set: Record<string, string>, remove: string[]) => Promise<unknown>
  }
  let { of, name, keys, refs, changes = [], offers, given = [], connect = false, save }: Props = $props()

  let adding = $state(false)
  let editing = $state<string | null>(null)
  let key = $state('')
  let value = $state('')
  let raw = $state(false)
  let text = $state('')
  let error = $state('')
  let note = $state('')
  let hidden = $state(false)
  let root: HTMLElement
  const parsed = $derived(parseEnv(raw ? text : ''))
  const names = $derived([...parsed.values.keys()])
  const fresh = $derived(names.filter((n) => !keys.includes(n)))
  const replaced = $derived(names.filter((n) => keys.includes(n)))
  // What was removed is still in the running version, so it stays in sight until the deploy.
  const removed = $derived(changes.filter((c) => c.how === 'removed' && c.what.startsWith('env:')).map((c) => c.what.slice(4)))
  const changed = $derived(new Map(changes.map((c) => [c.what.replace(/^env:/, ''), c.how])))

  async function edit(next: string | null) {
    const ref = refs.find((r) => r.key === next && r.alone)
    ;[adding, editing, key, error, note] = [next === null, next, next ?? '', '', '']
    value = ref ? `\${${ref.service}.${ref.target}}` : ''
    await tick()
    root.querySelector<HTMLElement>(next === null ? 'form input' : 'form textarea')?.focus()
  }
  // The most common first step: the address of a database of this project.
  const hint = $derived(!connect || refs.length || adding || hidden ? undefined : offers.find((o) => o.service !== name && o.service !== 'shared' && o.key.endsWith('_URL')))

  function done() {
    ;[adding, editing, key, value] = [false, null, '', '']
  }

  async function put(set: Record<string, string>, remove: string[] = []) {
    if (tooBig({ set, remove })) throw new Error('This is more than 64 KB. Save it in smaller parts.')
    await save(set, remove)
  }
  async function submit() {
    await put({ [key.trim()]: value })
    done()
  }
  async function remove(name: string) {
    try {
      await put({}, [name])
      error = ''
    } catch (e) {
      error = message(e)
    }
  }
  async function copyRef(k: string) {
    const text = `\${${name}.${k}}`
    note = (await navigator.clipboard?.writeText(text).then(() => `Copied ${text}.`, () => '')) || `Write ${text} in another service.`
  }
  const shared = $derived(name !== 'shared' && offers.some((o) => o.service === 'shared'))
  const GIVEN: Record<string, string> = { HOST: 'The name of the service on the network of the project.', PORT: 'The port the app listens on.', DOMAIN: 'The first domain of the app.' }
  function closeRaw() {
    raw = false
    text = ''
  }
</script>

{#snippet form(fixed: boolean)}
  <Form run={submit} action={fixed ? 'Save' : 'Add'} disabled={!key.trim()}>
    <div class="grid items-start gap-2 sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
      {#if fixed}
        <code class="flex min-h-9 items-center text-xs break-all">{key}</code>
      {:else}
        <Input variant="code" bind:value={key} aria-label="Name" required pattern="\s*[A-Za-z_][A-Za-z0-9_]*\s*" title="Letters, numbers and _, not starting with a number" maxlength={128} placeholder="VARIABLE_NAME" autocomplete="off" autocapitalize="off" spellcheck="false" />
      {/if}
      <div class="grid gap-1"><ServiceReferenceInput bind:value label={fixed ? `new value of ${key}` : 'value'} {offers} /></div>
    </div>
    {#if !fixed && keys.includes(key.trim())}<p class="text-warn text-xs">This name exists. Saving replaces its value.</p>{/if}
    {#if fixed && !value}<p class="text-muted-ink text-xs">The old value is never shown. Now empty, so an empty value is saved.</p>{/if}
    {#snippet extra()}<Button type="button" onclick={done}>Cancel</Button>{/snippet}
  </Form>
{/snippet}

<section bind:this={root} class="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-4">
  <header class="flex flex-wrap items-center gap-2 border-b pb-4">
    <h2 class="min-w-0 flex-1 basis-40 text-base font-medium">{keys.length} {of.charAt(0).toUpperCase() + of.slice(1)} {keys.length === 1 ? 'Variable' : 'Variables'}</h2>
    {#if shared}<Button variant="ghost" onclick={async () => { await edit(null); value = '${shared.' }}><Icon name="project" />Shared variable</Button>{/if}
    <Button variant="ghost" onclick={() => (raw = true)}><Icon name="braces" />Raw editor</Button>
    <Button variant="accent" onclick={() => edit(null)}><Icon name="plus" />New variable</Button>
  </header>
  {#if error}<p role="alert" class="alert">{error}</p>{/if}
  {#if adding}<div class="bg-tile rounded-lg border p-3">{@render form(false)}</div>{/if}
  {#if hint}
    <div class="tint-primary flex min-h-12 items-center gap-3 rounded-lg px-4">
      <span class="text-primary"><Icon name={hint.icon} /></span>
      <p class="text-primary min-w-0 flex-1 text-sm">
        Trying to connect {hint.service}?
        <button
          class="underline underline-offset-2"
          onclick={async () => {
            await edit(null)
            ;[key, value] = [hint.key, hint.text]
          }}>Add {hint.key}</button
        >
      </p>
      <button type="button" class="icon-btn text-muted-ink" aria-label="Hide this tip" onclick={() => (hidden = true)}><Icon name="close" /></button>
    </div>
  {/if}
  {#if keys.length || removed.length}
    <ul class="grid gap-2">
      {#each keys as k (k)}
        {@const own = refs.filter((r) => r.key === k)}
        {@const how = changed.get(k)}
        <li class="min-w-0 rounded-lg {how ? 'tint-s2' : 'bg-tile'}">
          {#if editing === k}
            <div class="p-3">{@render form(true)}</div>
          {:else}
            <div class="flex min-h-14 items-center gap-3 pl-4">
              <span class="text-muted-ink"><Icon name="braces" /></span>
              <div class="grid min-w-0 flex-1 grid-cols-[minmax(0,1fr)] items-center gap-x-4 gap-y-0.5 py-2 sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                <code class="truncate text-[13px]" title={k}>{k}</code>
                <span class="flex min-w-0 flex-wrap items-center gap-x-2 text-[13px]">
                  {#if !own[0]?.alone}<span class="text-muted-ink tracking-widest" aria-label="Hidden value">*******</span>{/if}
                  {#each own as r, i (i)}
                    <code class="min-w-0 break-all {r.broken ? 'text-bad' : 'text-primary'}">{'${'}{r.service}.{r.target}}</code>{#if r.broken}<span class="text-bad text-xs">does not exist</span>{/if}
                  {/each}
                  {#if how}<span class="text-s2 text-xs">{how === 'added' ? 'New' : 'Edited'}</span>{/if}
                </span>
              </div>
              <Menu label="More for {k}" variant="more" panelClass="right-0 w-48">
                {#snippet button()}<Icon name="more" />{/snippet}
                <button type="button" role="menuitem" tabindex="-1" class="menu-item" onclick={() => edit(k)}>Edit</button>
                <button type="button" role="menuitem" tabindex="-1" class="menu-item" onclick={() => copyRef(k)}>Copy reference</button>
                <button type="button" role="menuitem" tabindex="-1" class="menu-item text-bad" onclick={() => remove(k)}>Remove</button>
              </Menu>
            </div>
          {/if}
        </li>
      {/each}
      {#each removed as k (k)}
        <li class="tint-s2 text-muted-ink flex min-h-14 items-center gap-3 rounded-lg px-4"><Icon name="braces" /><code class="min-w-0 flex-1 truncate text-[13px] line-through" title={k}>{k}</code><span class="text-xs">Removed with the next deploy</span></li>
      {/each}
    </ul>
  {:else if !adding}
    <div class="text-muted-ink grid justify-items-center gap-1 rounded-lg border border-dashed px-6 py-10 text-center">
      <p>No variables yet.</p>
      <p class="text-xs">Add one, or paste a whole .env file in the raw editor.</p>
    </div>
  {/if}
  <p role="status" class="text-muted-ink text-xs empty:hidden">{note}</p>
  {#if given.length}
    <details class="group/given border-t pt-2" open>
      <summary class="flex min-h-11 cursor-pointer list-none items-center gap-2 text-sm [&::-webkit-details-marker]:hidden">
        <span class="text-muted-ink -rotate-90 transition-transform group-open/given:rotate-0"><Icon name="down" /></span>{given.length} {given.length === 1 ? 'variable' : 'variables'} added by Temuku
      </summary>
      <p class="text-muted-ink border-t px-4 pt-4 pb-2 text-sm">Other services can refer to these, as <code>{'${'}{name}.{given[0]}}</code>. They are not put into the container, and a variable of the same name above wins.</p>
      <ul class="grid gap-1 px-4">
        {#each given as k (k)}
          <li class="flex min-h-14 min-w-0 items-center gap-4 py-1">
            <div class="min-w-0 flex-1">
              <code class="block truncate text-[13px]">{k}</code>
              <p class="text-muted-ink truncate text-xs">{GIVEN[k] ?? ''}</p>
            </div>
            <Button size="sm" aria-label="Copy the reference to {k}" onclick={() => copyRef(k)}>Reference</Button>
          </li>
        {/each}
      </ul>
    </details>
  {/if}
</section>

{#if raw}
  <Modal title="Raw editor" onclose={closeRaw}>
    <Form
      run={async () => {
        await put(Object.fromEntries(parsed.values))
        closeRaw()
      }}
      action={names.length === 1 ? 'Save 1 value' : `Save ${names.length} values`}
      disabled={!names.length || parsed.problems.length > 0}
    >
      <label class="grid gap-1">
        <span>NAME=value, one per line, or a whole .env file</span>
        <Textarea variant="code" rows={12} placeholder={'LOG_LEVEL=info\nDATABASE_URL=${postgres.DATABASE_URL}'} bind:value={text} autocomplete="off" autocapitalize="off" spellcheck="false"></Textarea>
      </label>
      <p class="text-muted-ink text-xs">Saved values are never shown, so this starts empty. Names that are not in the text stay as they are.</p>
      <div role="status" class="grid gap-1.5 text-xs">
        {#each parsed.problems as p (p.line)}<p class="text-bad">Line {p.line} {p.text}</p>{/each}
        {#if fresh.length}<p class="break-words"><strong>New:</strong> {fresh.join(', ')}</p>{/if}
        {#if replaced.length}<p class="break-words"><strong>Replaced:</strong> {replaced.join(', ')}</p>{/if}
        {#if parsed.repeated.length}<p class="text-warn break-words">Written more than once, the last one counts: {parsed.repeated.join(', ')}</p>{/if}
        {#if parsed.references.length}<p class="text-warn break-words">Temuku fills in {'${service.NAME}'}, but not {'${NAME}'}. That stays as written in: {parsed.references.join(', ')}</p>{/if}
      </div>
    </Form>
  </Modal>
{/if}
