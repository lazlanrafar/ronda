<script lang="ts">
  import Button from '../atoms/button.svelte'
  import Card from './card.svelte'

  let { title, note }: { title: string; note: string } = $props()
</script>

<Card icon="alert" {title} {note}><Button variant="primary" href="/">Back to all servers</Button></Card>
