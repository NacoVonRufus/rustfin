<script lang="ts" module>
  // Only the chart types and components the app draws, so the bundle stays small.
  import * as echarts from "echarts/core";
  import { BarChart, LineChart, HeatmapChart, SunburstChart, TreemapChart, PieChart } from "echarts/charts";
  import { GridComponent, TooltipComponent, LegendComponent, MarkLineComponent, MarkAreaComponent, VisualMapContinuousComponent } from "echarts/components";
  import { CanvasRenderer } from "echarts/renderers";

  echarts.use([
    BarChart,
    LineChart,
    HeatmapChart,
    SunburstChart,
    TreemapChart,
    PieChart,
    GridComponent,
    TooltipComponent,
    LegendComponent,
    VisualMapContinuousComponent,
    MarkLineComponent,
    MarkAreaComponent,
    CanvasRenderer,
  ]);

  export type ChartOption = Record<string, unknown>;
  export type ChartClick = { seriesIndex?: number; dataIndex: number; data: unknown; value: unknown };
</script>

<script lang="ts">
  import { readChartTheme, echartsTheme, type ChartTheme } from "$lib/chartTheme";
  import { isDark } from "$lib/theme.svelte";

  // ECharts in a box: built from the live tokens, rebuilt when the theme flips, resized with its box,
  // disposed on unmount. `option` receives the active palette so series colours follow the theme too.
  let {
    option,
    label,
    height = 280,
    onclick,
  }: {
    option: (t: ChartTheme) => ChartOption;
    /** What the chart shows, for screen readers (the table view carries the values). */
    label: string;
    height?: number;
    onclick?: (e: ChartClick) => void;
  } = $props();

  let el: HTMLDivElement;
  let chart = $state.raw<echarts.ECharts>();
  let theme = $state.raw<ChartTheme>();
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

  $effect(() => {
    isDark(); // dependency: a theme switch re-reads the tokens and rebuilds the chart
    const t = readChartTheme();
    const c = echarts.init(el, echartsTheme(t));
    const ro = new ResizeObserver(() => c.resize());
    ro.observe(el);
    theme = t;
    chart = c;
    // Dev only: lets the headless checks compare a chart's data with its table view.
    if (import.meta.env.DEV) (el as HTMLDivElement & { __chart?: unknown }).__chart = c;
    return () => {
      ro.disconnect();
      c.dispose();
    };
  });

  $effect(() => {
    if (!chart || !theme) return;
    chart.setOption(
      { animation: !still, animationDuration: 450, animationEasing: "cubicOut", animationDurationUpdate: 250, ...option(theme) },
      { notMerge: true },
    );
  });

  $effect(() => {
    if (!chart || !onclick) return;
    const c = chart;
    const h = onclick;
    c.on("click", (e) => h(e as unknown as ChartClick));
    return () => c.off("click");
  });
</script>

<div class="chart" role="img" aria-label={label} bind:this={el} style:height="{height}px"></div>

<style>
  .chart {
    width: 100%;
    min-width: 0;
  }
</style>
