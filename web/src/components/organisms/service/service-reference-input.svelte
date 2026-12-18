<script lang="ts">
  import { tick } from 'svelte'
  import { insert, refsIn, typing, type Offer } from '../../../projects'
  import Icon from '../../atoms/icon.svelte'

  /** A value that may hold references. Typing `${` or the button opens the list of what there is. */
  let { value = $bindable(), label, offers, placeholder = 'Value or ${service.NAME}', readonly = false }: { value: string; label: string; offers: Offer[]; placeholder?: string; readonly?: boolean } = $props()

  const id = $props.id()
  let field: HTMLTextAreaElement
  let root: HTMLElement
  let list = $state<HTMLElement>()
  let open = $state(false)
  let active = $state(0)
  let filter = $state('')
  const shown = $derived(offers.filter((o) => `${o.service}.${o.key}`.toLowerCase().includes(filter)))
  // The variables of shared projects are not known here: the hub marks those references once they are saved.
  const unknown = $derived(refsIn(value).filter((r) => !r.service.includes('.') && !offers.some((o) => o.service === r.service && o.key === r.target)))

  function look() {
    if (readonly) return
    const found = typing(value, field.selectionStart)
    ;[open, filter, active] = [!!found, found?.filter ?? '', 0]
  }

  async function pick(offer: Offer | undefined) {
    if (!offer) return
    const next = insert(value, field.selectionStart, offer.text)
    value = next.text
    open = false
    await tick()
    field.focus()
    field.setSelectionRange(next.caret, next.caret)
  }

  async function move(to: number) {
    active = (to + shown.length) % shown.length
    await tick()
    list?.children[active]?.scrollIntoView({ block: 'nearest' })
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing) return
    if (open && shown.length) {
      if (e.key === 'ArrowDown') return e.preventDefault(), move(active + 1)
      if (e.key === 'ArrowUp') return e.preventDefault(), move(active - 1)
      if (e.key === 'Enter' || (e.key === 'Tab' && !e.shiftKey)) return e.preventDefault(), pick(shown[active])
    }
    if (e.key === 'Escape' && open) {
      // Only the list closes, not what it is in.
      e.preventDefault()
      e.stopPropagation()
      open = false
    } else if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault()
      field.form?.requestSubmit()
    }
  }
</script>

<div bind:this={root} class="relative min-w-0" onfocusout={(e) => !root.contains(e.relatedTarget as Node) && (open = false)}>
  <textarea
    bind:this={field}
    bind:value
    rows="1"
    class="input field-sizing-content max-h-48 min-h-10 resize-none py-2.5 pr-11 text-xs/5 break-all lg:min-h-9 lg:py-2"
    role="combobox"
    aria-label={label}
    aria-autocomplete="list"
    aria-expanded={open}
    aria-controls="{id}-list"
    aria-activedescendant={open && shown.length ? `${id}-${active}` : undefined}
    aria-describedby={unknown.length ? `${id}-note` : undefined}
    {placeholder}
    {readonly}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    oninput={look}
    onclick={look}
    {onkeydown}
  ></textarea>
  <button
    type="button"
    hidden={readonly}
    class="text-muted-ink hover:text-ink hover:bg-muted absolute top-1 right-1 grid size-8 place-items-center rounded-md lg:size-7"
    aria-label="Add a reference to {label}"
    title="Add a reference"
    onclick={() => {
      ;[open, filter, active] = [!open, '', 0]
      field.focus()
    }}><Icon name="braces" /></button
  >
  {#if open}
    <ul bind:this={list} id="{id}-list" role="listbox" aria-label="References" class="bg-card absolute inset-x-0 top-full z-30 mt-1 max-h-72 overflow-y-auto overscroll-contain rounded-lg border p-1.5 shadow-lg">
      {#each shown as o, i (o.text)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="{id}-{i}"
          role="option"
          aria-selected={i === active}
          class="flex min-h-9 cursor-pointer items-center gap-2.5 rounded-md px-2 {i === active ? 'bg-muted' : ''}"
          onpointerdown={(e) => e.preventDefault()}
          onpointermove={() => (active = i)}
          onclick={() => pick(o)}
        >
          <span class="text-muted-ink"><Icon name={o.icon} /></span>
          <code class="min-w-0 flex-1 truncate text-xs">{o.key}</code>
          <span class="text-muted-ink max-w-[40%] truncate text-xs">{o.service}</span>
        </li>
      {:else}
        <li class="text-muted-ink px-2 py-2 text-xs" role="presentation">{offers.length ? 'Nothing has this name.' : 'No other service has variables yet.'}</li>
      {/each}
    </ul>
  {/if}
</div>
{#if unknown.length}<p id="{id}-note" class="text-warn text-xs break-words">{unknown.map((r) => `\${${r.service}.${r.target}}`).join(', ')} {unknown.length === 1 ? 'does' : 'do'} not exist. You can save it, but a deploy waits until it does.</p>{/if}
