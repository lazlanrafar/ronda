<script lang="ts">
  import ContainerHistory from './ContainerHistory.svelte'
  import Modal from './Modal.svelte'
  import RangePicker from './RangePicker.svelte'

  let { id, name, onclose }: { id: string; name: string; onclose: () => void } = $props()
</script>

<Modal title={name} {onclose}>
  <div class="grid gap-4">
    <div class="justify-self-start"><RangePicker /></div>
    <ContainerHistory {id} {name} />
  </div>
</Modal>
