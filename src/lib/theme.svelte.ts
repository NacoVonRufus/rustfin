// Theme preference: "system" follows prefers-color-scheme; "light"/"dark" force it via <html data-theme>.
// The inline script in src/app.html applies the stored choice before first paint.

export type ThemePref = "system" | "light" | "dark";
const KEY = "rustfin2-theme";

function stored(): ThemePref {
  try {
    const v = localStorage.getItem(KEY);
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

const media = window.matchMedia("(prefers-color-scheme: dark)");

export const theme = $state({ pref: stored(), systemDark: media.matches });
media.addEventListener("change", (e) => (theme.systemDark = e.matches));

export const isDark = () => theme.pref === "dark" || (theme.pref === "system" && theme.systemDark);

export function setTheme(pref: ThemePref) {
  theme.pref = pref;
  const root = document.documentElement;
  if (pref === "system") delete root.dataset.theme;
  else root.dataset.theme = pref;
  try {
    if (pref === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, pref);
  } catch {
    /* storage unavailable: the choice lasts for this session only */
  }
}

export const toggleTheme = () => setTheme(isDark() ? "light" : "dark");
