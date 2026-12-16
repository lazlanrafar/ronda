<script module lang="ts">
  const PATHS = {
    server: 'M4 5h16v5H4zM4 14h16v5H4zM8 7.5h.01M8 16.5h.01',
    settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M13 5v4M11 15v4',
    cpu: 'M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4',
    ram: 'M3 8h18v8H3zM7 11v2M12 11v2M17 11v2M6 16v3M12 16v3M18 16v3',
    disk: 'M4 4h16v16H4zM12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8M12 12h.01',
    network: 'M8 20V5M4 9l4-4l4 4M16 4v15M12 15l4 4l4-4',
    alert: 'M12 4l9 16H3zM12 10v4M12 17h.01',
    chart: 'M4 4v16h16M8 14l3-4l3 2l5-6',
    list: 'M4 6h16M4 12h16M4 18h10',
    process: 'M4 5h16v14H4zM8 10l3 2l-3 2M13 15h3',
    bell: 'M6 16V11a6 6 0 0 1 12 0v5l2 2H4zM10 21h4',
    lock: 'M5 11h14v9H5zM8 11V8a4 4 0 0 1 8 0v3',
    menu: 'M4 4h16v16H4zM10 4v16',
    logout: 'M14 4H5v16h9M10 12h10M16 8l4 4l-4 4',
    plus: 'M12 5v14M5 12h14',
  }
  export type IconName = keyof typeof PATHS
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props()
</script>

<svg class="size-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={PATHS[name]} />
</svg>
