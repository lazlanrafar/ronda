<script lang="ts">
  import Input from '../../atoms/input.svelte'
  let { username = $bindable(), email = $bindable() }: { username: string; email: string } = $props()
</script>

<label class="grid gap-1">
  <span>Username</span>
  <Input bind:value={username} required minlength={2} maxlength={32} pattern="[a-zA-Z0-9._\-]+" title="Letters, numbers, dots, dashes and underscores" autocomplete="username" autocapitalize="off" spellcheck="false" />
</label>
<label class="grid gap-1">
  <span>Email, optional</span>
  <Input type="email" bind:value={email} maxlength={254} autocomplete="email" />
</label>
