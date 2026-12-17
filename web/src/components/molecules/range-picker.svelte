<script lang="ts">
  import { currentRange } from '../../history.svelte'
  import { setQuery } from '../../router.svelte'
  import Segmented from '../atoms/segmented.svelte'

  const options = { '1h': '1h', '24h': '24h', '7d': '7d', '30d': '30d' }
</script>

<Segmented label="Time range" {options} value={currentRange()} onpick={(r) => setQuery('range', r === '24h' ? null : r)} />
