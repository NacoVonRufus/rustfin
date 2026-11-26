// Chart colours come from the --chart-* CSS variables in src/styles/tokens.css, read at runtime,
// so ECharts and the UI share one source of truth and follow the active theme.
// Rules (DESIGN.md › Charts): categorical slots in fixed order, never cycled; a 9th series folds into
// « Autres »; light slots 2, 6 and 8 sit under 3:1 on white, so every chart ships direct labels or its table.

export type ChartTheme = {
  categorical: string[]; // 8 slots
  sequential: string[]; // 7 steps, low → high
  diverging: string[]; // 7 steps, strongest loss → neutral → strongest gain
  gain: string;
  loss: string;
  surface: string;
  text: string;
  textMuted: string;
  grid: string;
  axis: string;
  fontFamily: string;
};

const range = (prefix: string, n: number, css: CSSStyleDeclaration) =>
  Array.from({ length: n }, (_, i) => css.getPropertyValue(`--${prefix}-${i + 1}`).trim());

/** Reads the palette for the theme active on <html> right now. Call again after a theme change. */
export function readChartTheme(root: Element = document.documentElement): ChartTheme {
  const css = getComputedStyle(root);
  const v = (name: string) => css.getPropertyValue(`--${name}`).trim();
  return {
    categorical: range("chart-cat", 8, css),
    sequential: range("chart-seq", 7, css),
    diverging: range("chart-div", 7, css),
    gain: v("color-gain"),
    loss: v("color-loss"),
    surface: v("chart-surface"),
    text: v("chart-text"),
    textMuted: v("chart-text-muted"),
    grid: v("chart-grid"),
    axis: v("chart-axis"),
    fontFamily: v("font-sans"),
  };
}

/** Plain ECharts theme object (pass to echarts.init(el, echartsTheme(readChartTheme()))). */
export function echartsTheme(t: ChartTheme) {
  const axis = {
    axisLine: { lineStyle: { color: t.axis } },
    axisTick: { show: false },
    axisLabel: { color: t.textMuted, fontSize: 12 },
    splitLine: { lineStyle: { color: t.grid } },
  };
  return {
    color: t.categorical,
    backgroundColor: "transparent",
    textStyle: { fontFamily: t.fontFamily, color: t.text },
    title: { textStyle: { color: t.text, fontWeight: 600 }, subtextStyle: { color: t.textMuted } },
    legend: { textStyle: { color: t.textMuted } },
    tooltip: {
      backgroundColor: t.surface,
      borderColor: t.axis,
      textStyle: { color: t.text, fontFamily: t.fontFamily },
    },
    categoryAxis: axis,
    valueAxis: { ...axis, axisLine: { show: false } },
    timeAxis: axis,
    line: { symbolSize: 8, lineStyle: { width: 2 } },
    bar: { itemStyle: { borderRadius: [4, 4, 0, 0] } },
    visualMap: { inRange: { color: t.sequential } },
  };
}
