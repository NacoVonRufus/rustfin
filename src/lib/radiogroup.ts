// Keyboard model of a role="radiogroup" built from buttons: one tab stop (the checked one), arrows move and select.
export function radiogroup(node: HTMLElement) {
  const radios = () => [...node.querySelectorAll<HTMLElement>('[role="radio"]')];
  const sync = () => {
    const rs = radios();
    const checked = rs.find((r) => r.getAttribute("aria-checked") === "true") ?? rs[0];
    rs.forEach((r) => (r.tabIndex = r === checked ? 0 : -1));
  };
  const keydown = (e: KeyboardEvent) => {
    const step = ({ ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 } as Record<string, number>)[e.key];
    if (!step) return;
    e.preventDefault();
    const rs = radios();
    const next = rs[(rs.indexOf(document.activeElement as HTMLElement) + step + rs.length) % rs.length];
    next.focus();
    next.click();
  };
  const observer = new MutationObserver(sync);
  observer.observe(node, { subtree: true, childList: true, attributeFilter: ["aria-checked"] });
  sync();
  node.addEventListener("keydown", keydown);
  return {
    destroy() {
      observer.disconnect();
      node.removeEventListener("keydown", keydown);
    },
  };
}
