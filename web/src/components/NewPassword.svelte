<script lang="ts">
  let { value = $bindable(), label = 'Password' }: { value: string; label?: string } = $props()
</script>

<label class="grid gap-1">
  <span>{label}, at least 10 characters</span>
  <input class="input" type="password" bind:value required minlength="10" autocomplete="new-password" />
</label>
