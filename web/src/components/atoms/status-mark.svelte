<script lang="ts">
  import type { Status } from '../../types'

  let { status }: { status: Status } = $props()
</script>

<!-- The shape differs too: filled circle, square, open circle. -->
<span
  class="size-2 shrink-0 {status === 'online' ? 'bg-ok rounded-full' : status === 'offline' ? 'bg-bad' : 'border-muted-ink rounded-full border'}"
  aria-hidden="true"
></span>
