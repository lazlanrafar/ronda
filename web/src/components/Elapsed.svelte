<script lang="ts">
  /** Counts up as 00:04. `since` is in unix seconds. */
  let { since }: { since: number } = $props()
  let now = $state(Date.now() / 1000)
  $effect(() => {
    const timer = setInterval(() => (now = Date.now() / 1000), 1000)
    return () => clearInterval(timer)
  })
  const two = (n: number) => String(Math.floor(n)).padStart(2, '0')
  const secs = $derived(Math.max(0, now - since))
</script>

<span class="tabular-nums">({two(secs / 60)}:{two(secs % 60)})</span>
