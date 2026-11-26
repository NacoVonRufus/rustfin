<script lang="ts">
  // Trend at a glance beside a figure: muted line, the latest month as a dot. Decorative — the figure
  // beside it and the charts below carry the values. Gaps (null) break the line.
  let { values, width = 120, height = 32 }: { values: (number | null)[]; width?: number; height?: number } = $props();

  const geo = $derived.by(() => {
    const nums = values.filter((v): v is number => v !== null);
    if (nums.length < 2) return null;
    const lo = Math.min(...nums);
    const span = Math.max(...nums) - lo || 1;
    const pad = 4;
    const x = (i: number) => pad + (i * (width - 2 * pad)) / (values.length - 1);
    const y = (v: number) => height - pad - ((v - lo) * (height - 2 * pad)) / span;
    let d = "";
    let pen = false;
    values.forEach((v, i) => {
      if (v === null) return void (pen = false);
      d += `${pen ? "L" : "M"}${x(i).toFixed(1)} ${y(v).toFixed(1)}`;
      pen = true;
    });
    const last = values.length - 1;
    const lv = values[last];
    return { d, dot: lv === null ? null : { cx: x(last), cy: y(lv) } };
  });
</script>

{#if geo}
  <svg class="spark" viewBox="0 0 {width} {height}" {width} {height} aria-hidden="true">
    <path d={geo.d} />
    {#if geo.dot}<circle cx={geo.dot.cx} cy={geo.dot.cy} r="3.5" />{/if}
  </svg>
{/if}

<style>
  .spark {
    display: block;
    overflow: visible;
  }
  path {
    fill: none;
    stroke: var(--color-ink-muted);
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  circle {
    fill: var(--chart-cat-1);
    stroke: var(--color-surface);
    stroke-width: 2;
  }
</style>
