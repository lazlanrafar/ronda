<script lang="ts">
  import Card from '../components/Card.svelte'

  let { title, note }: { title: string; note: string } = $props()
</script>

<Card icon="alert" {title} {note}><a class="btn btn-primary" href="/">Back to all servers</a></Card>
