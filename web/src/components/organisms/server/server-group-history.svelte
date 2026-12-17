<script lang="ts">
  import ServerContainerHistory from './server-container-history.svelte'
  import Modal from '../../molecules/modal.svelte'
  import RangePicker from '../../molecules/range-picker.svelte'

  let { id, name, onclose }: { id: string; name: string; onclose: () => void } = $props()
</script>

<Modal title={name} {onclose}>
  <div class="grid gap-4">
    <div class="justify-self-start"><RangePicker /></div>
    <ServerContainerHistory {id} {name} />
  </div>
</Modal>
