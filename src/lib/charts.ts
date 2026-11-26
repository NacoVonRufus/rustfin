// Dashboard series (pre-computed in Rust, see src-tauri/src/dash.rs) → ECharts options. No calculation
// here beyond picking colours and labels; values stay integer cents and are formatted by $lib/money.
import type { ChartTheme } from "$lib/chartTheme";
import type { DashPoint, Labelled, Matrix, Member, NetWorthPoint, Node, PropertyEquity } from "$lib/api";
import { formatCents, formatCentsCompact } from "$lib/money";

const monthShortFmt = new Intl.DateTimeFormat("fr-FR", { month: "short", year: "2-digit" });
const monthLongFmt = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" });
const date = (key: string) => new Date(`${key}-01T12:00`);
/** "2026-09" → "sept. 26" (axes). */
export const monthShort = (key: string) => monthShortFmt.format(date(key));
/** "2026-09" → "septembre 2026" (titles, tooltips, tables). */
export const monthLong = (key: string) => monthLongFmt.format(date(key));

const eurosSigned = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0, signDisplay: "exceptZero" });
/** Heatmap cell text, signed and without the currency: 24012 → "+240", 180000 → "+1,8 k". */
export const compactSigned = (cents: number) =>
  (Math.abs(cents) < 100_000 ? eurosSigned.format(cents / 100) : formatCentsCompact(cents, true).replace(/\s?€/, "")).replace(/-/g, "−");
const monthOnlyFmt = new Intl.DateTimeFormat("fr-FR", { month: "short" });
/** Dense month axis: the year only where it changes ("oct. 25", "nov.", …, "janv. 26"). */
const monthTick = (key: string, i: number) => (i === 0 || key.endsWith("-01") ? monthShort(key) : monthOnlyFmt.format(date(key)));

const esc = (s: string) =>
  s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

/** Tooltip row: a short line key in the series colour, the value strong, the name after it. */
const row = (color: string, value: string, name: string) =>
  `<div style="display:flex;align-items:center;gap:8px;line-height:1.7">` +
  `<span style="width:12px;height:2px;border-radius:1px;background:${color}"></span>` +
  `<strong style="font-weight:600;min-width:7.5em;text-align:right">${esc(value)}</strong>` +
  `<span style="opacity:.75">${esc(name)}</span></div>`;
const head = (s: string) => `<div style="font-weight:600;margin-bottom:4px">${esc(s)}</div>`;

/** Text that sits on a filled mark: near-black or white by the fill's luminance, same in both themes. */
export function inkOn(hex: string): string {
  const n = parseInt(hex.replace("#", ""), 16);
  const lin = (c: number) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  const l = 0.2126 * lin((n >> 16) & 255) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255);
  return l > 0.36 ? "#111827" : "#ffffff";
}

/** Members store a light categorical slot colour (see the wizard palette); charts use that slot in the active theme. */
const LIGHT_SLOTS = ["#0571b0", "#e09c08", "#009e73", "#6a4ec7", "#d45e05", "#4eb0e6", "#c672a1", "#ada202"];
export const memberColor = (t: ChartTheme, m: Member | undefined, fallbackSlot = 0) => {
  const slot = m ? LIGHT_SLOTS.indexOf(m.color.toLowerCase()) : -1;
  return slot >= 0 ? t.categorical[slot] : (m?.color ?? t.categorical[fallbackSlot % 8]);
};

const axisMoney = { formatter: (v: number) => formatCentsCompact(Math.round(v)) };
const tooltipBase = (t: ChartTheme) => ({
  backgroundColor: t.surface,
  borderColor: t.axis,
  borderWidth: 1,
  padding: [8, 12],
  textStyle: { color: t.text, fontSize: 12 },
  extraCssText: "box-shadow: 0 8px 24px rgb(0 0 0 / 0.12); border-radius: 6px;",
});

/** Asset classes that hold money somewhere in the window; the index is the colour slot (colour follows the class). */
export const visibleClasses = (classes: Labelled[], series: DashPoint[]) =>
  classes.map((c, i) => ({ ...c, i })).filter((c) => series.some((p) => p.classes[c.i] !== 0));

// ---------- 2. Évolution du patrimoine ----------

export function evolutionOption(
  t: ChartTheme, series: DashPoint[], classes: Labelled[], forecast: NetWorthPoint[] = [], notes: Record<string, string> = {},
) {
  const shown = visibleClasses(classes, series);
  const hasDebt = series.some((p) => p.debt_cents !== 0);
  const n = series.length;
  const ahead = forecast.length && n ? forecast : [];
  const pad: null[] = ahead.map(() => null);
  const area = (name: string, color: string, data: (number | null)[]) => ({
    type: "line",
    name,
    stack: "patrimoine",
    data,
    symbol: "none",
    color,
    // The 2px surface-coloured line is the gap between stacked bands.
    lineStyle: { width: 2, color: t.surface },
    areaStyle: { color, opacity: 0.42 },
    emphasis: { disabled: true },
  });
  return {
    grid: { left: 8, right: 112, top: 16, bottom: 68, containLabel: true }, // room for a two-line legend at 900px
    legend: { bottom: 0, left: 0, icon: "roundRect", itemWidth: 12, itemHeight: 8, itemGap: 16, textStyle: { color: t.textMuted } },
    xAxis: { type: "category", boundaryGap: false, data: [...series, ...ahead].map((p) => monthShort(p.month)) },
    yAxis: { type: "value", axisLabel: axisMoney, splitNumber: 4 },
    tooltip: {
      ...tooltipBase(t),
      trigger: "axis",
      axisPointer: { type: "line", lineStyle: { color: t.axis } },
      formatter: (ps: { dataIndex: number }[]) => {
        const i = ps[0].dataIndex;
        if (i >= n) {
          const f = ahead[i - n];
          return (
            head(monthLong(f.month) + " (prévision)") +
            row(t.text, formatCents(f.net_cents), "Patrimoine net prévu") +
            row(t.textMuted, formatCents(f.financial_cents), "Placements") +
            (f.property_cents ? row(t.textMuted, formatCents(f.property_cents), "Immobilier") : "") +
            (hasDebt ? row(t.textMuted, formatCents(-f.debt_cents), "Dette restante") : "")
          );
        }
        const p = series[i];
        return (
          head(monthLong(p.month)) +
          row(t.text, formatCents(p.net_cents), "Patrimoine net") +
          shown.map((c) => row(t.categorical[c.i], formatCents(p.classes[c.i]), c.label)).reverse().join("") +
          (hasDebt ? row(t.categorical[7], formatCents(-p.debt_cents), "Dette restante") : "") +
          (notes[p.month]
            ? `<div style="margin-top:6px;max-width:22em;white-space:normal;color:${t.textMuted}">${esc(notes[p.month])}</div>`
            : "")
        );
      },
    },
    series: [
      ...shown.map((c) => area(c.label, t.categorical[c.i], [...series.map((p) => p.classes[c.i]), ...pad])),
      ...(hasDebt ? [area("Dette restante", t.categorical[7], [...series.map((p) => -p.debt_cents), ...pad])] : []),
      {
        type: "line",
        name: "Patrimoine net",
        data: [...series.map((p) => p.net_cents), ...pad],
        color: t.text,
        symbol: "circle",
        symbolSize: 8,
        showSymbol: false,
        lineStyle: { width: 2.5, color: t.text },
        itemStyle: { borderColor: t.surface, borderWidth: 2 },
        endLabel: {
          show: !ahead.length, // with a forecast, the label goes to its end
          color: t.text,
          fontWeight: 600,
          formatter: (p: { value: number }) => `Net\n${formatCentsCompact(p.value)}`,
        },
        z: 10,
      },
      ...(ahead.length
        ? [
            {
              type: "line",
              name: "Prévision",
              // starts on the last real month, so the dashed line continues the solid one
              data: [...series.slice(0, -1).map(() => null), series[n - 1].net_cents, ...ahead.map((f) => f.net_cents)],
              color: t.text,
              symbol: "none",
              lineStyle: { width: 2, color: t.text, type: "dashed" },
              endLabel: { show: true, color: t.textMuted, fontWeight: 600, formatter: (p: { value: number }) => `Prévu\n${formatCentsCompact(p.value)}` },
              markArea: {
                silent: true,
                itemStyle: { color: t.textMuted, opacity: 0.08 },
                label: { formatter: "Prévision", color: t.textMuted, position: "insideTop" },
                data: [[{ xAxis: n }, { xAxis: n + ahead.length - 1 }]],
              },
              z: 9,
            },
          ]
        : []),
    ],
  };
}

// ---------- heatmaps ----------

type Cell = { value: [number, number, number]; itemStyle: { color: string; borderWidth?: number }; label: { color: string; fontWeight?: number } };

/** `extra` appends summary columns/rows after the data, labelled in bold. */
function heatmap(t: ChartTheme, m: Matrix, cells: Cell[], ramp: string[], label: (v: number) => string, tip: (r: number, c: number, v: number) => string, xLabel: (c: Labelled, i: number) => string, extra = { cols: [] as string[], rows: [] as string[] }) {
  const bold = (value: string) => ({ value, textStyle: { fontWeight: 700, color: t.text } });
  return {
    grid: { left: 8, right: 8, top: 8, bottom: 8, containLabel: true },
    xAxis: {
      type: "category",
      position: "top",
      data: [...m.cols.map(xLabel), ...extra.cols.map(bold)],
      splitArea: { show: false },
      axisLine: { show: false },
      axisLabel: { color: t.textMuted, interval: 0, fontSize: 12 },
    },
    yAxis: {
      type: "category",
      inverse: true,
      data: [...m.rows.map((r) => r.label), ...extra.rows.map(bold)],
      axisLine: { show: false },
      axisLabel: { color: t.text, fontSize: 12, width: 150, overflow: "truncate" },
    },
    tooltip: {
      ...tooltipBase(t),
      trigger: "item",
      formatter: (p: { value: [number, number, number] }) => tip(p.value[1], p.value[0], p.value[2]),
    },
    // ECharts requires a visualMap on heatmaps; each cell also carries its exact step colour (and the
    // matching label ink), which is what is drawn.
    visualMap: { show: false, type: "continuous", dimension: 2, min: Math.min(...cells.map((c) => c.value[2]), 0), max: Math.max(...cells.map((c) => c.value[2]), 1), inRange: { color: ramp } },
    series: [
      {
        type: "heatmap",
        data: cells,
        label: { show: true, fontSize: 12, fontWeight: 500, formatter: (p: { value: [number, number, number] }) => label(p.value[2]) },
        itemStyle: { borderColor: t.surface, borderWidth: 2, borderRadius: 4 },
        emphasis: { itemStyle: { borderColor: t.text, borderWidth: 2 } },
      },
    ],
  };
}

/** 3. Members × account kinds, sequential by amount; zero cells stay empty. */
export function memberKindOption(t: ChartTheme, m: Matrix) {
  const max = Math.max(1, ...m.cells.flat());
  const cells: Cell[] = [];
  m.cells.forEach((r, ri) =>
    r.forEach((v, ci) => {
      if (v === 0) return;
      // Steps 2..7 of the ramp: the palest step is too close to the card for a filled cell.
      const color = t.sequential[1 + Math.min(5, Math.floor((v / max) * 6))];
      cells.push({ value: [ci, ri, v], itemStyle: { color }, label: { color: inkOn(color) } });
    }),
  );
  return heatmap(
    t,
    m,
    cells,
    t.sequential.slice(1),
    (v) => formatCentsCompact(v),
    (r, c, v) => head(`${m.rows[r].label} · ${m.cols[c].label}`) + `<div><strong>${esc(formatCents(v))}</strong></div><div style="opacity:.75">Cliquez pour voir les comptes</div>`,
    (c) => c.label,
  );
}

/** 4. Accounts × months, diverging and centred on zero (same scale both ways), with a Total row and
 *  Total / monthly-average columns on their own scale so sums don't wash out the monthly cells. */
export function deltasOption(t: ChartTheme, m: Matrix) {
  const n = m.cols.length;
  const R = m.rows.length;
  const avg = (v: number) => Math.round(v / Math.max(1, n));
  const grand = m.col_totals.reduce((a, b) => a + b, 0);
  const summary: [number, number, number][] = [
    ...m.row_totals.flatMap((v, ri): [number, number, number][] => [[n, ri, v], [n + 1, ri, avg(v)]]),
    ...m.col_totals.map((v, ci): [number, number, number] => [ci, R, v]),
    [n, R, grand],
    [n + 1, R, avg(grand)],
  ];
  const step = (v: number, max: number) => t.diverging[v === 0 ? 3 : 3 + Math.sign(v) * Math.min(3, Math.ceil((Math.abs(v) / max) * 3))];
  // Summary cells are inset (wider surface border) and bold, so they read as computed, not as one more month.
  const cell = (value: [number, number, number], max: number, sum = false): Cell => {
    const color = step(value[2], max);
    return { value, itemStyle: { color, borderWidth: sum ? 5 : undefined }, label: { color: inkOn(color), fontWeight: sum ? 700 : undefined } };
  };
  const max = Math.max(1, ...m.cells.flat().map(Math.abs));
  const sMax = Math.max(1, ...summary.map((c) => Math.abs(c[2])));
  const cells = [...m.cells.flatMap((r, ri) => r.map((v, ci) => cell([ci, ri, v], max))), ...summary.map((v) => cell(v, sMax, true))];
  const colName = (c: number) => (c === n ? "Total sur la période" : c === n + 1 ? "Moyenne mensuelle" : monthLong(m.cols[c].key));
  return heatmap(
    t,
    m,
    cells,
    t.diverging,
    (v) => (v === 0 ? "0" : compactSigned(v)),
    (r, c, v) => head(`${r === R ? "Tous les comptes" : m.rows[r].label} · ${colName(c)}`) + `<div><strong>${esc(formatCents(v, true))}</strong>${c < n ? " sur le mois" : c === n + 1 ? " par mois" : ""}</div>`,
    (c, i) => monthTick(c.key, i),
    { cols: ["Total", "Moyenne"], rows: ["Total"] },
  );
}

// ---------- 5. Répartition ----------

type TreeDatum = { name: string; value: number; itemStyle?: { color: string }; label?: { color: string }; children?: TreeDatum[] };

/** `hex` drawn at `opacity` over `bg` (both #rrggbb): the colour a label actually sits on. */
function over(hex: string, bg: string, opacity: number): string {
  const ch = (h: string, k: number) => parseInt(h.slice(1 + 2 * k, 3 + 2 * k), 16);
  return "#" + [0, 1, 2].map((k) => Math.round(ch(hex, k) * opacity + ch(bg, k) * (1 - opacity)).toString(16).padStart(2, "0")).join("");
}

/** Opacity per depth below the member ring (accounts, then supports): depth reads as a lighter step. */
export const DEPTH_OPACITY = [1, 0.82, 0.64];

function treeData(t: ChartTheme, root: Node, members: Member[]): TreeDatum[] {
  const walk = (n: Node, color: string, depth: number): TreeDatum => ({
    name: n.label,
    value: n.value_cents,
    label: { color: inkOn(over(color, t.surface, DEPTH_OPACITY[Math.min(depth, 2)])) },
    children: n.children.filter((c) => c.value_cents > 0).map((c) => walk(c, color, depth + 1)),
  });
  return root.children
    .filter((m) => m.value_cents > 0)
    .map((m, i) => {
      const color = memberColor(t, members.find((x) => x.id === m.id), i);
      return { ...walk(m, color, 0), itemStyle: { color } };
    });
}

const treeTip = (t: ChartTheme, total: number) => ({
  ...tooltipBase(t),
  formatter: (p: { name: string; value: number; treePathInfo?: { name: string }[] }) => {
    const path = (p.treePathInfo ?? []).slice(1).map((x) => x.name).filter(Boolean);
    const pct = total > 0 ? new Intl.NumberFormat("fr-FR", { style: "percent", maximumFractionDigits: 1 }).format(p.value / total) : "";
    return head(path.join(" › ") || p.name) + `<div><strong>${esc(formatCents(p.value))}</strong> · ${esc(pct)} du total</div>`;
  },
});

export function sunburstOption(t: ChartTheme, root: Node, members: Member[]) {
  return {
    tooltip: treeTip(t, root.value_cents),
    series: [
      {
        type: "sunburst",
        data: treeData(t, root, members),
        radius: ["14%", "96%"],
        sort: undefined,
        nodeClick: "rootToNode",
        itemStyle: { borderColor: t.surface, borderWidth: 2, borderRadius: 4 },
        label: {
          fontSize: 11,
          minAngle: 16,
          overflow: "truncate",
          width: 72,
          // The member ring already names the owner: « Livret A Thomas » inside Thomas reads « Livret A ».
          formatter: (p: { name: string; treePathInfo?: { name: string }[] }) => {
            const m = p.treePathInfo?.[1]?.name;
            return m && p.name !== m && p.name.endsWith(" " + m) ? p.name.slice(0, -m.length - 1) : p.name;
          },
        },
        // Depth reads through a lighter step of the member's colour; the gap separates neighbours.
        levels: [
          {},
          { label: { rotate: "tangential", fontWeight: 600 } },
          { itemStyle: { opacity: DEPTH_OPACITY[1] }, label: { rotate: "radial" } },
          // Support names only once zoomed in (they become level 2 then): at full view they collide.
          { itemStyle: { opacity: DEPTH_OPACITY[2] }, label: { show: false } },
        ],
        emphasis: { focus: "ancestor" },
      },
    ],
  };
}

export function treemapOption(t: ChartTheme, root: Node, members: Member[]) {
  return {
    tooltip: treeTip(t, root.value_cents),
    series: [
      {
        type: "treemap",
        name: root.label, // the breadcrumb's first crumb, to zoom back out
        data: treeData(t, root, members),
        top: 8,
        left: 0,
        right: 0,
        bottom: 36,
        roam: false,
        nodeClick: "zoomToNode",
        breadcrumb: {
          bottom: 0,
          left: 0,
          itemStyle: { color: t.surface, borderColor: t.axis, textStyle: { color: t.text } },
          emphasis: { itemStyle: { color: t.grid } },
        },
        label: { fontSize: 12, formatter: (p: { name: string; value: number }) => `${p.name}\n${formatCentsCompact(p.value)}` },
        upperLabel: { show: true, height: 22, fontWeight: 600 },
        itemStyle: { borderColor: t.surface, borderWidth: 2, gapWidth: 2, borderRadius: 4 },
        levels: [
          { itemStyle: { borderWidth: 0, gapWidth: 4 } },
          { itemStyle: { gapWidth: 2, opacity: DEPTH_OPACITY[1] } },
          { itemStyle: { gapWidth: 2, opacity: DEPTH_OPACITY[2] } },
        ],
      },
    ],
  };
}

// ---------- 6. Immobilier ----------

export function equityOption(t: ChartTheme, e: PropertyEquity, today: string | null) {
  const pts = e.points;
  const value = t.categorical[0];
  const owed = t.categorical[4];
  const equity = t.categorical[2];
  const i = today ? pts.findIndex((p) => p.month === today) : -1;
  const j = pts.findIndex((p) => p.projected);
  // Projections run decades: label Januaries only, every `step` years, so ticks stay evenly spaced.
  const y0 = Number(pts[0]?.month.slice(0, 4));
  const years = Number(pts.at(-1)?.month.slice(0, 4)) - y0;
  const step = Math.max(1, Math.ceil(years / 8));
  const yearly = years >= 3;
  return {
    grid: { left: 8, right: 72, top: 24, bottom: 56, containLabel: true },
    legend: { bottom: 0, left: 0, itemWidth: 14, itemHeight: 8, itemGap: 16, textStyle: { color: t.textMuted } },
    xAxis: {
      type: "category",
      boundaryGap: false,
      data: pts.map((p) => (yearly ? p.month.slice(0, 4) : monthShort(p.month))),
      axisLabel: yearly
        ? { interval: (k: number) => pts[k].month.endsWith("-01") && (Number(pts[k].month.slice(0, 4)) - y0) % step === 0 }
        : undefined,
    },
    yAxis: { type: "value", axisLabel: axisMoney, splitNumber: 4 },
    tooltip: {
      ...tooltipBase(t),
      trigger: "axis",
      axisPointer: { type: "line", lineStyle: { color: t.axis } },
      formatter: (ps: { dataIndex: number }[]) => {
        const p = pts[ps[0].dataIndex];
        return (
          head(monthLong(p.month) + (p.projected ? " (projection)" : "")) +
          row(value, formatCents(p.value_cents), "Valeur (part de la famille)") +
          row(owed, formatCents(p.outstanding_cents), "Capital restant dû") +
          row(equity, formatCents(p.equity_cents), "Part nette (valeur − prêt)")
        );
      },
    },
    series: [
      // Outstanding capital, then the equity stacked on it: the band between the two lines is the equity.
      { type: "line", name: "Capital restant dû", stack: "e", data: pts.map((p) => p.outstanding_cents), color: owed, symbol: "none", lineStyle: { width: 2, color: owed } },
      {
        type: "line",
        name: "Part nette (valeur − prêt)",
        stack: "e",
        data: pts.map((p) => p.equity_cents),
        color: equity,
        symbol: "none",
        lineStyle: { width: 0 },
        areaStyle: { color: equity, opacity: 0.18 },
      },
      {
        type: "line",
        name: "Valeur (part de la famille)",
        data: pts.map((p) => p.value_cents),
        color: value,
        symbol: "none",
        lineStyle: { width: 2, color: value },
        markLine:
          i >= 0
            ? {
                symbol: "none",
                silent: true,
                lineStyle: { color: t.textMuted, type: "solid", width: 1 },
                // Set to the right of the line, clear of the y-axis labels.
                label: { formatter: "Aujourd’hui", color: t.textMuted, position: "end", align: "left", padding: [0, 0, 0, 4] },
                data: [{ xAxis: i }],
              }
            : undefined,
        markArea:
          j >= 0
            ? {
                silent: true,
                itemStyle: { color: t.textMuted, opacity: 0.08 },
                label: { formatter: "Projection", color: t.textMuted, position: "insideTop" },
                data: [[{ xAxis: j }, { xAxis: pts.length - 1 }]],
              }
            : undefined,
      },
    ],
  };
}

/** Several properties: each one's net equity stacked, so the top line is the family's total real-estate equity. */
export function portfolioOption(t: ChartTheme, equities: PropertyEquity[], today: string | null) {
  const months = [...new Set(equities.flatMap((e) => e.points.map((p) => p.month)))].sort();
  // Projections end with each property's last loan: carry the last point on so a band doesn't drop to 0.
  const at = equities.map((e) => {
    const byMonth = new Map(e.points.map((p) => [p.month, p]));
    const last = e.points.at(-1);
    for (const m of months) if (!byMonth.has(m) && last && m > last.month) byMonth.set(m, { ...last, month: m, projected: true });
    return byMonth;
  });
  const i = today ? months.indexOf(today) : -1;
  const color = (k: number) => t.categorical[k] ?? t.textMuted;
  return {
    grid: { left: 8, right: 72, top: 24, bottom: 56, containLabel: true },
    legend: { bottom: 0, left: 0, itemWidth: 14, itemHeight: 8, itemGap: 16, textStyle: { color: t.textMuted } },
    xAxis: { type: "category", boundaryGap: false, data: months.map(monthShort) },
    yAxis: { type: "value", axisLabel: axisMoney, splitNumber: 4 },
    tooltip: {
      ...tooltipBase(t),
      trigger: "axis",
      axisPointer: { type: "line", lineStyle: { color: t.axis } },
      formatter: (ps: { dataIndex: number }[]) => {
        const m = months[ps[0].dataIndex];
        const total = at.reduce((s, a) => s + (a.get(m)?.equity_cents ?? 0), 0);
        const projected = at.some((a) => a.get(m)?.projected);
        return (
          head(monthLong(m) + (projected ? " (projection)" : "")) +
          equities.map((e, k) => row(color(k), formatCents(at[k].get(m)?.equity_cents ?? 0), e.label)).join("") +
          row(t.textMuted, formatCents(total), "Total")
        );
      },
    },
    series: equities.map((e, k) => ({
      type: "line",
      name: e.label,
      stack: "p",
      // A negative equity (loan above the family's share) lowers the total instead of stacking below 0.
      stackStrategy: "all",
      data: months.map((m) => at[k].get(m)?.equity_cents ?? 0),
      color: color(k),
      symbol: "none",
      lineStyle: { width: 1.5, color: color(k) },
      areaStyle: { color: color(k), opacity: 0.22 },
      markLine:
        k === 0 && i >= 0
          ? {
              symbol: "none",
              silent: true,
              lineStyle: { color: t.textMuted, type: "solid", width: 1 },
              label: { formatter: "Aujourd’hui", color: t.textMuted, position: "end" },
              data: [{ xAxis: i }],
            }
          : undefined,
    })),
  };
}

export type LoanYear = { year: string; capital: number; interest: number; insurance: number };

/** One stacked bar per calendar year: capital repaid, interest, insurance. Past years are faded. */
export function loanYearsOption(t: ChartTheme, years: LoanYear[], thisYear: string) {
  const capital = t.categorical[2];
  const interest = t.categorical[4];
  const insurance = t.categorical[1];
  const hasInsurance = years.some((y) => y.insurance > 0);
  const bar = (name: string, color: string, pick: (y: LoanYear) => number) => ({
    type: "bar",
    name,
    stack: "y",
    color,
    barCategoryGap: "30%",
    data: years.map((y) => ({ value: pick(y), itemStyle: { color, opacity: y.year < thisYear ? 0.45 : 1 } })),
  });
  return {
    grid: { left: 8, right: 24, top: 24, bottom: 36, containLabel: true },
    legend: { bottom: 0, left: 0, itemWidth: 14, itemHeight: 8, itemGap: 16, textStyle: { color: t.textMuted } },
    xAxis: { type: "category", data: years.map((y) => y.year) },
    yAxis: { type: "value", axisLabel: axisMoney, splitNumber: 4 },
    tooltip: {
      ...tooltipBase(t),
      trigger: "axis",
      axisPointer: { type: "shadow" },
      formatter: (ps: { dataIndex: number }[]) => {
        const y = years[ps[0].dataIndex];
        return (
          head(y.year + (y.year < thisYear ? " (payé)" : y.year === thisYear ? " (en cours)" : "")) +
          row(capital, formatCents(y.capital), "Capital remboursé") +
          row(interest, formatCents(y.interest), "Intérêts") +
          (hasInsurance ? row(insurance, formatCents(y.insurance), "Assurance") : "") +
          row(t.textMuted, formatCents(y.capital + y.interest + y.insurance), "Total versé dans l'année")
        );
      },
    },
    series: [
      bar("Capital remboursé", capital, (y) => y.capital),
      bar("Intérêts", interest, (y) => y.interest),
      ...(hasInsurance ? [bar("Assurance", insurance, (y) => y.insurance)] : []),
    ],
  };
}

/** What the loan costs in total: the borrowed capital, then interest and insurance on top. */
export function loanCostOption(t: ChartTheme, principal: number, interest: number, insurance: number) {
  const parts = [
    { name: "Capital emprunté", value: principal, color: t.categorical[2] },
    { name: "Intérêts", value: interest, color: t.categorical[4] },
    { name: "Assurance", value: insurance, color: t.categorical[1] },
  ].filter((p) => p.value > 0);
  const total = parts.reduce((s, p) => s + p.value, 0);
  const pct = new Intl.NumberFormat("fr-FR", { style: "percent", maximumFractionDigits: 1 });
  return {
    legend: { bottom: 0, left: "center", itemWidth: 14, itemHeight: 8, itemGap: 16, textStyle: { color: t.textMuted } },
    tooltip: {
      ...tooltipBase(t),
      trigger: "item",
      formatter: (p: { name: string; value: number; color: string }) => row(p.color, formatCents(p.value), `${p.name} · ${pct.format(total ? p.value / total : 0)}`),
    },
    series: [
      {
        type: "pie",
        radius: ["55%", "85%"],
        center: ["50%", "45%"],
        label: { show: false },
        itemStyle: { borderColor: t.surface, borderWidth: 2, borderRadius: 4 },
        data: parts.map((p) => ({ name: p.name, value: p.value, itemStyle: { color: p.color } })),
      },
    ],
  };
}

// ---------- Plus-values: value vs « total versé » ----------

/** Months where some « total versé » is known: deposits line, value line, the band between is the gain. */
export function investedOption(t: ChartTheme, series: DashPoint[]) {
  const pts = series.filter((p) => p.invested_cents !== 0 || p.invested_value_cents !== 0);
  const paid = t.categorical[4];
  const value = t.categorical[0];
  return {
    grid: { left: 8, right: 24, top: 24, bottom: 36, containLabel: true },
    legend: { bottom: 0, left: 0, itemWidth: 14, itemHeight: 8, itemGap: 16, textStyle: { color: t.textMuted } },
    xAxis: { type: "category", boundaryGap: false, data: pts.map((p) => p.month), axisLabel: { formatter: monthTick } },
    yAxis: { type: "value", axisLabel: axisMoney, splitNumber: 4 },
    tooltip: {
      ...tooltipBase(t),
      trigger: "axis",
      axisPointer: { type: "line", lineStyle: { color: t.axis } },
      formatter: (ps: { dataIndex: number }[]) => {
        const p = pts[ps[0].dataIndex];
        const gain = p.invested_value_cents - p.invested_cents;
        return (
          head(monthLong(p.month)) +
          row(value, formatCents(p.invested_value_cents), "Valeur") +
          row(paid, formatCents(p.invested_cents), "Total versé") +
          row(t.textMuted, formatCents(gain, true), gain < 0 ? "Moins-value" : "Plus-value")
        );
      },
    },
    series: [
      { type: "line", name: "Total versé", data: pts.map((p) => p.invested_cents), color: paid, symbol: "none", lineStyle: { width: 2, color: paid } },
      { type: "line", name: "Valeur", data: pts.map((p) => p.invested_value_cents), color: value, symbol: "none", lineStyle: { width: 2, color: value } },
    ],
  };
}

// ---------- Famille: allocation donut ----------

export function donutOption(t: ChartTheme, classes: Labelled[], point: DashPoint) {
  const shown = classes.map((c, i) => ({ ...c, i })).filter((c) => point.classes[c.i] > 0);
  const total = shown.reduce((s, c) => s + point.classes[c.i], 0);
  return {
    tooltip: {
      ...tooltipBase(t),
      trigger: "item",
      formatter: (p: { name: string; value: number; color: string }) =>
        row(p.color, formatCents(p.value), `${p.name} · ${new Intl.NumberFormat("fr-FR", { style: "percent", maximumFractionDigits: 0 }).format(total ? p.value / total : 0)}`),
    },
    series: [
      {
        type: "pie",
        radius: ["58%", "92%"],
        label: { show: false },
        itemStyle: { borderColor: t.surface, borderWidth: 2, borderRadius: 4 },
        data: shown.map((c) => ({ name: c.label, value: point.classes[c.i], itemStyle: { color: t.categorical[c.i] } })),
      },
    ],
  };
}
