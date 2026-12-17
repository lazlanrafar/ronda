<script lang="ts">
  import Icon from '../../components/atoms/icon.svelte'
  import RangePicker from '../../components/molecules/range-picker.svelte'
  import ServiceMetrics from '../../components/organisms/service/service-metrics.svelte'
  import type { Service } from '../../projects'

  let { services, server }: { services: Service[]; server: string } = $props()
</script>

<div class="grid gap-8">
  <div class="justify-self-start"><RangePicker /></div>
  {#each services as service (service.id)}
    <section class="grid min-w-0 gap-4">
      <h2 class="flex items-center gap-2.5 text-base"><span class="text-muted-ink"><Icon name={service.icon} /></span>{service.name}</h2>
      <ServiceMetrics {service} {server} />
    </section>
  {:else}
    <p class="text-muted-ink">This project has no services yet.</p>
  {/each}
</div>
