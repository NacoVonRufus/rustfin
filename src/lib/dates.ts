// French typed dates ↔ the ISO keys the backend stores. Text fields, not <input type="date">: the
// platform pickers differ between webviews and are slow from the keyboard.

/** "06/2019", "6-2019", "2019-06" → "2019-06"; null when unreadable. */
export function parseMonthFr(text: string): string | null {
  const t = text.trim();
  const fr = /^(\d{1,2})\s*[/.\- ]\s*(\d{4})$/.exec(t);
  const iso = /^(\d{4})-(\d{1,2})$/.exec(t);
  const [y, m] = fr ? [fr[2], +fr[1]] : iso ? [iso[1], +iso[2]] : ["", 0];
  return y && m >= 1 && m <= 12 ? `${y}-${String(m).padStart(2, "0")}` : null;
}

/** "15/06/2019", "15.6.2019", "2019-06-15" → "2019-06-15"; null when unreadable or not a real day. */
export function parseDateFr(text: string): string | null {
  const t = text.trim();
  const fr = /^(\d{1,2})[/.\-](\d{1,2})[/.\-](\d{4})$/.exec(t);
  const iso = /^(\d{4})-(\d{2})-(\d{2})$/.exec(t);
  const [y, m, d] = fr ? [+fr[3], +fr[2], +fr[1]] : iso ? [+iso[1], +iso[2], +iso[3]] : [0, 0, 0];
  const dt = new Date(Date.UTC(y, m - 1, d));
  if (!y || dt.getUTCMonth() !== m - 1 || dt.getUTCDate() !== d) return null;
  return `${y}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
}

/** "2019-06" → "06/2019", "2019-06-15" → "15/06/2019". */
export const isoToFr = (iso: string) => iso.split("-").reverse().join("/");
