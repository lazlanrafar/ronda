<script lang="ts">
  import { tick } from 'svelte'
  import { message } from '../../../api'
  import { tooBig } from '../../../deploy'
  import { formatEnv, parseEnv, parseJson } from '../../../dotenv'
  import type { Offer } from '../../../projects'
  import type { Change, Ref } from '../../../types'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'
  import Textarea from '../../atoms/textarea.svelte'
  import Form from '../../molecules/form.svelte'
  import Segmented from '../../atoms/segmented.svelte'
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
    /** Names and values that every app offers by itself. */
    given?: Record<string, string>
    /** Suggests to use a database of the project. */
    connect?: boolean
    save: (set: Record<string, string>, remove: string[]) => Promise<unknown>
    /** The saved values. Only admins in the browser can read them, and each read is noted. */
    load?: () => Promise<Record<string, string>>
  }
  let { of, name, keys, refs, changes = [], offers, given = {}, connect = false, save, load }: Props = $props()

  let adding = $state(false)
  let editing = $state<string | null>(null)
  let key = $state('')
  let value = $state('')
  let raw = $state(false)
  let text = $state('')
  let error = $state('')
  let note = $state('')
  let hidden = $state(false)
  /** Read once when first needed, forgotten after each save. */
  let values = $state.raw<Record<string, string> | null>(null)
  let open = $state.raw<string[]>([])
  /** The raw editor starts with the saved values, so a line taken out is removed. */
  let whole = $state(false)
  let format = $state<'env' | 'json'>('env')
  let busy = $state(false)
  let failed = $state('')
  let copied = $state('')
  let root: HTMLElement
  const parsed = $derived(raw && format === 'json' ? parseJson(text) : parseEnv(raw ? text : ''))
  const names = $derived([...parsed.values.keys()])
  const fresh = $derived(names.filter((n) => !keys.includes(n)))
  const replaced = $derived(names.filter((n) => keys.includes(n) && (!whole || values?.[n] !== parsed.values.get(n))))
  const dropped = $derived(whole ? keys.filter((k) => !parsed.values.has(k)) : [])
  const edits = $derived(fresh.length + replaced.length + dropped.length)
  // What was removed is still in the running version, so it stays in sight until the deploy.
  const removed = $derived(changes.filter((c) => c.how === 'removed' && c.what.startsWith('env:')).map((c) => c.what.slice(4)))
  const changed = $derived(new Map(changes.map((c) => [c.what.replace(/^env:/, ''), c.how])))

  async function edit(next: string | null) {
    const ref = refs.find((r) => r.key === next && r.alone)
    ;[adding, editing, key, error, note] = [next === null, next, next ?? '', '', '']
    value = ref ? `\${${ref.service}.${ref.target}}` : ''
    failed = ''
    if (next !== null && load) {
      try {
        value = (await saved())[next] ?? value
      } catch (e) {
        error = message(e)
      }
    }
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
    values = null
  }
  async function send(e: SubmitEvent) {
    e.preventDefault()
    if (busy) return
    busy = true
    try {
      await put({ [key.trim()]: value })
      ;[failed, open] = ['', open.filter((k) => k !== key.trim())]
      done()
    } catch (x) {
      failed = message(x)
    } finally {
      busy = false
    }
  }
  async function remove(name: string) {
    try {
      await put({}, [name])
      error = ''
    } catch (e) {
      error = message(e)
    }
  }
  async function saved() {
    if (!values) values = await load!()
    return values
  }
  async function peek(k: string) {
    try {
      await saved()
      open = open.includes(k) ? open.filter((x) => x !== k) : [...open, k]
    } catch (e) {
      error = message(e)
    }
  }
  async function copyValue(k: string, known?: string) {
    try {
      const v = known ?? (await saved())[k] ?? ''
      note = await navigator.clipboard?.writeText(v).then(() => `Copied the value of ${k}.`, () => '') || 'Copying needs https. Show the value and copy it by hand.'
    } catch (e) {
      error = message(e)
    }
  }
  function toggle(k: string) {
    open = open.includes(k) ? open.filter((x) => x !== k) : [...open, k]
  }
  /** The other tab shows the same values, when they can be read. */
  function switchTo(next: 'env' | 'json') {
    if (next === format) return
    if (!parsed.problems.length) {
      const all = Object.fromEntries(parsed.values)
      text = next === 'json' ? JSON.stringify(all, null, 2) : formatEnv(all)
    }
    format = next
  }
  async function copyRaw() {
    copied = (await navigator.clipboard?.writeText(text).then(() => `Copied the ${format === 'json' ? 'JSON' : '.env'}.`, () => '')) || 'Copying needs https. Select the text and copy it by hand.'
  }
  async function openRaw() {
    raw = true
    format = 'env'
    if (!load) return
    try {
      text = formatEnv(await saved())
      whole = true
    } catch (e) {
      error = message(e)
    }
  }
  async function copyRef(k: string) {
    const text = `\${${name}.${k}}`
    note = (await navigator.clipboard?.writeText(text).then(() => `Copied ${text}.`, () => '')) || `Write ${text} in another service.`
  }
  const shared = $derived(name !== 'shared' && offers.some((o) => o.service === 'shared'))
  const GIVEN: Record<string, string> = { HOST: 'Its name on the network of the project.', PORT: 'The port the app listens on.', DOMAIN: 'The first domain of the app.' }
  function closeRaw() {
    raw = false
    text = ''
    whole = false
    format = 'env'
    copied = ''
  }
</script>

{#snippet form(fixed: boolean)}
  <form class="grid gap-2" onsubmit={send}>
    <div class="flex flex-wrap items-start gap-2">
      {#if fixed}
        <code class="flex min-h-10 min-w-0 flex-1 basis-40 items-center gap-3 pl-2 text-[13px]" title={key}><span class="text-muted-ink"><Icon name="braces" /></span><span class="truncate">{key}</span></code>
      {:else}
        <Input variant="code" class="min-w-0 flex-1 basis-40" bind:value={key} aria-label="Name" required pattern="\s*[A-Za-z_][A-Za-z0-9_]*\s*" title="Letters, numbers and _, not starting with a number" maxlength={128} placeholder="VARIABLE_NAME" autocomplete="off" autocapitalize="off" spellcheck="false" />
      {/if}
      <div class="grid min-w-0 flex-[2] basis-56 gap-1"><ServiceReferenceInput bind:value label={fixed ? `new value of ${key}` : 'value'} {offers} /></div>
      {#if fixed}
        <span class="flex shrink-0 items-center">
          <button type="button" class="icon-btn text-muted-ink hover:text-ink" aria-label="Cancel" onclick={done}><Icon name="close" /></button>
          <button class="icon-btn text-primary" aria-label="Save {key}" disabled={busy}><Icon name="check" /></button>
        </span>
      {:else}
        <span class="flex shrink-0 items-center gap-2">
          <Button variant="accent" pending={busy} disabled={!key.trim()}><Icon name="check" />Add</Button>
          <Button type="button" onclick={done}>Cancel</Button>
        </span>
      {/if}
    </div>
    {#if !fixed && keys.includes(key.trim())}<p class="text-warn text-xs">This name exists. Saving replaces its value.</p>{/if}
    {#if fixed && !value && !load}<p class="text-muted-ink text-xs">The old value is not shown. Now empty, so an empty value is saved.</p>{/if}
    {#if failed}<p role="alert" class="alert">{failed}</p>{/if}
  </form>
{/snippet}

{#snippet peekers(k: string, known?: string)}
  <span class="flex shrink-0 items-center sm:opacity-0 sm:group-focus-within:opacity-100 sm:group-hover:opacity-100 {open.includes(k) ? 'sm:opacity-100' : ''}">
    <button type="button" class="icon-btn text-muted-ink hover:text-ink" aria-label="{open.includes(k) ? 'Hide' : 'Show'} the value of {k}" aria-pressed={open.includes(k)} onclick={() => (known === undefined ? peek(k) : toggle(k))}><Icon name={open.includes(k) ? 'unwatch' : 'watch'} /></button>
    <button type="button" class="icon-btn text-muted-ink hover:text-ink" aria-label="Copy the value of {k}" onclick={() => copyValue(k, known)}><Icon name="copy" /></button>
  </span>
{/snippet}

<section bind:this={root} class="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-4">
  <header class="flex flex-wrap items-center gap-2 border-b pb-4">
    <h2 class="min-w-0 flex-1 basis-40 text-base">{keys.length} {of.charAt(0).toUpperCase() + of.slice(1)} {keys.length === 1 ? 'Variable' : 'Variables'}</h2>
    {#if shared}<Button variant="ghost" onclick={async () => { await edit(null); value = '${shared.' }}><Icon name="project" />Shared variable</Button>{/if}
    <Button variant="ghost" onclick={openRaw}><Icon name="braces" />Raw editor</Button>
    <Button variant="accent" onclick={() => edit(null)}><Icon name="plus" />New variable</Button>
  </header>
  {#if error}<p role="alert" class="alert">{error}</p>{/if}
  {#if adding}<div class="bg-tile rounded-md p-2">{@render form(false)}</div>{/if}
  {#if hint}
    <div class="tint-primary flex min-h-11 items-center gap-3 rounded-md px-3">
      <span class="text-primary"><Icon name={hint.icon} /></span>
      <p class="text-primary min-w-0 flex-1 text-[13px]">
        Trying to connect {hint.service}?
        <button
          class="underline underline-offset-2"
          onclick={async () => {
            // The form hides the tip, so its key and text are read before it opens.
            const { key: k, text } = hint
            await edit(null)
            ;[key, value] = [k, text]
          }}>Add {hint.key}</button
        >
      </p>
      <button type="button" class="icon-btn text-muted-ink" aria-label="Hide this tip" onclick={() => (hidden = true)}><Icon name="close" /></button>
    </div>
  {/if}
  {#if keys.length || removed.length}
    <ul class="grid gap-1">
      {#each keys as k (k)}
        {@const own = refs.filter((r) => r.key === k)}
        {@const how = changed.get(k)}
        <li class="group min-w-0 rounded-md {how ? 'tint-s2' : 'bg-tile'}">
          {#if editing === k}
            <div class="p-2">{@render form(true)}</div>
          {:else}
            <div class="flex min-h-11 items-center gap-3 pl-3">
              <span class="text-muted-ink"><Icon name="braces" /></span>
              <div class="grid min-w-0 flex-1 grid-cols-[minmax(0,1fr)] items-center gap-x-4 gap-y-0.5 py-2 sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                <code class="truncate text-[13px]" title={k}>{k}</code>
                <div class="flex min-w-0 items-center gap-1">
                {#if open.includes(k) && values}
                  <code class="bg-card min-w-0 flex-1 rounded-md border px-3 py-2 text-[13px] break-all whitespace-pre-wrap">{values[k] ?? ''}</code>
                {:else}
                <span class="flex min-w-0 flex-wrap items-center gap-x-2 text-[13px]">
                  {#if !own[0]?.alone}<span class="text-muted-ink tracking-widest" aria-label="Hidden value">*******</span>{/if}
                  {#each own as r, i (i)}
                    <code class="min-w-0 break-all {r.broken ? 'text-bad' : 'text-primary'}">{'${'}{r.service}.{r.target}}</code>{#if r.broken}<span class="text-bad text-xs">does not exist</span>{/if}
                  {/each}
                  {#if how}<span class="text-s2 text-xs">{how === 'added' ? 'New' : 'Edited'}</span>{/if}
                </span>
                {/if}
                {#if load}{@render peekers(k)}{/if}
                </div>
              </div>
              <Menu label="More for {k}" variant="more" panelClass="right-0 w-48">
                {#snippet button()}<Icon name="more" />{/snippet}
                <button type="button" role="menuitem" tabindex="-1" class="menu-item flex items-center gap-2" onclick={() => edit(k)}><Icon name="settings" />Edit</button>
                <button type="button" role="menuitem" tabindex="-1" class="menu-item flex items-center gap-2" onclick={() => copyRef(k)}><Icon name="braces" />Copy reference</button>
                <button type="button" role="menuitem" tabindex="-1" class="menu-item text-bad flex items-center gap-2" onclick={() => remove(k)}><Icon name="close" />Remove</button>
              </Menu>
            </div>
          {/if}
        </li>
      {/each}
      {#each removed as k (k)}
        <li class="tint-s2 text-muted-ink flex min-h-11 items-center gap-3 rounded-md px-3"><Icon name="braces" /><code class="min-w-0 flex-1 truncate text-[13px] line-through" title={k}>{k}</code><span class="text-xs">Removed with the next deploy</span></li>
      {/each}
    </ul>
  {:else if !adding}
    <div class="text-muted-ink grid justify-items-center gap-1 rounded-md border border-dashed px-6 py-10 text-center">
      <p>No variables yet.</p>
      <p class="text-xs">Add one, or paste a whole .env file in the raw editor.</p>
    </div>
  {/if}
  <p role="status" class="text-muted-ink text-xs empty:hidden">{note}</p>
  {#if Object.keys(given).length}
    {@const all = Object.entries(given)}
    <details class="group/given border-t pt-2" open>
      <summary class="flex min-h-11 cursor-pointer list-none items-center gap-2 text-sm [&::-webkit-details-marker]:hidden">
        <span class="text-muted-ink -rotate-90 transition-transform group-open/given:rotate-0"><Icon name="down" /></span>{all.length} {all.length === 1 ? 'variable' : 'variables'} added by Temuku
      </summary>
      <p class="text-muted-ink border-t px-2 pt-3 pb-2 text-[13px]">Other services can refer to these, as <code>{'${'}{name}.{all[0]![0]}}</code>. They are not put into the container, and a variable of the same name above wins.</p>
      <ul class="grid gap-1 px-2">
        {#each all as [k, v] (k)}
          <li class="group hover:bg-tile -mx-2 grid min-h-11 min-w-0 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 rounded-md px-2 py-1 sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)_auto]">
            <div class="min-w-0">
              <code class="block truncate text-[13px]">{k}</code>
              <p class="text-muted-ink truncate text-xs">{GIVEN[k] ?? ''}</p>
            </div>
            <div class="col-start-1 row-start-2 flex min-w-0 items-center gap-1 sm:col-start-2 sm:row-start-1">
              {#if open.includes(`given ${k}`)}<code class="bg-card min-w-0 flex-1 rounded-md border px-3 py-1.5 text-[13px] break-all">{v}</code>{:else}<span class="text-muted-ink text-[13px] tracking-widest" aria-label="Hidden value">*******</span>{/if}
              {@render peekers(`given ${k}`, v)}
            </div>
            <Button size="sm" class="sm:opacity-0 sm:group-focus-within:opacity-100 sm:group-hover:opacity-100" aria-label="Copy the reference to {k}" onclick={() => copyRef(k)}>Reference</Button>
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
        await put(Object.fromEntries([...parsed.values].filter(([k]) => fresh.includes(k) || replaced.includes(k))), dropped)
        closeRaw()
      }}
      action={edits === 1 ? 'Save 1 change' : `Save ${edits} changes`}
      disabled={!edits || parsed.problems.length > 0}
    >
      <Segmented label="Format" line options={{ env: 'ENV', json: 'JSON' }} value={format} onpick={switchTo} />
      <Textarea
        variant="code"
        rows={12}
        aria-label={format === 'json' ? 'Variables as JSON' : 'Variables as NAME=value, one per line, or a whole .env file'}
        placeholder={format === 'json' ? '{\n  "LOG_LEVEL": "info"\n}' : 'LOG_LEVEL=info\nDATABASE_URL=${postgres.DATABASE_URL}'}
        bind:value={text}
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
      ></Textarea>
      <p class="text-muted-ink text-xs">{whole ? 'These are the saved values. A line you take out is removed.' : 'Names that are not in the text stay as they are.'}</p>
      <div role="status" class="grid gap-1.5 text-xs">
        {#if copied}<p>{copied}</p>{/if}
        {#each parsed.problems as p, i (i)}<p class="text-bad">{format === 'json' ? 'The text' : `Line ${p.line}`} {p.text}</p>{/each}
        {#if fresh.length}<p class="break-words"><strong>New:</strong> {fresh.join(', ')}</p>{/if}
        {#if replaced.length}<p class="break-words"><strong>Replaced:</strong> {replaced.join(', ')}</p>{/if}
        {#if dropped.length}<p class="text-bad break-words"><strong>Removed:</strong> {dropped.join(', ')}</p>{/if}
        {#if parsed.repeated.length}<p class="text-warn break-words">Written more than once, the last one counts: {parsed.repeated.join(', ')}</p>{/if}
        {#if parsed.references.length}<p class="text-warn break-words">Temuku fills in {'${service.NAME}'}, but not {'${NAME}'}. That stays as written in: {parsed.references.join(', ')}</p>{/if}
      </div>
      {#snippet extra()}<Button type="button" variant="ghost" disabled={!text} onclick={copyRaw}><Icon name="copy" />Copy {format === 'json' ? 'JSON' : 'ENV'}</Button>{/snippet}
    </Form>
  </Modal>
{/if}
