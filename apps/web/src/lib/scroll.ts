/** How long the bar stays once the panel has stopped scrolling. */
const LINGER_MS = 900;
/** The least length of the bar, and how far it stays from the rounded ends of the panel. */
const LEAST = 28, INSET = 8;

/**
 * A panel that scrolls, with a thin bar of its own over its edge instead of the system's, which on Windows takes room from the
 * words and looks different in every browser. The bar shows while the panel scrolls or is pointed at and can be dragged; both
 * ends of the panel darken where there is more. What is added scrolls with nothing: it sticks to the top of the panel, where
 * it lies in the padding.
 */
export function scrolls(node: HTMLElement) {
  const rail = document.createElement('div');
  rail.className = 'scroll-rail';
  rail.setAttribute('aria-hidden', 'true');
  const [head, foot, bar] = ['scroll-shade head', 'scroll-shade foot', 'scroll-bar'].map((name) => {
    const part = document.createElement('div');
    part.className = name;
    rail.append(part);
    return part;
  });
  node.classList.add('scrolls');
  node.prepend(rail);
  const style = getComputedStyle(node), px = (value: string) => `${parseFloat(value) || 0}px`;
  rail.style.setProperty('--pad-top', px(style.paddingTop));
  rail.style.setProperty('--pad-left', px(style.paddingLeft));
  rail.style.setProperty('--pad-right', px(style.paddingRight));
  rail.style.setProperty('--gap', style.display.includes('flex') ? px(style.rowGap) : '0px');

  let height = 0, more = 0, room = 0, idle = 0;
  const follow = (): void => {
    const at = node.scrollTop;
    head.style.opacity = String(Math.min(1, at / 18));
    foot.style.opacity = String(Math.min(1, Math.max(0, more - at) / 18));
    if (more > 0) bar.style.transform = `translateY(${INSET + room * Math.min(1, at / more)}px)`;
  };
  const measure = (): void => {
    if (node.clientHeight !== height) rail.style.setProperty('--height', `${(height = node.clientHeight)}px`);
    const all = node.scrollHeight;
    more = all - height > 1 ? all - height : 0;
    const length = Math.max(LEAST, (height - 2 * INSET) * height / all);
    room = height - 2 * INSET - length;
    bar.style.height = `${length}px`;
    rail.classList.toggle('more', more > 0);
    follow();
  };
  const onScroll = (): void => {
    follow();
    rail.classList.add('busy');
    clearTimeout(idle);
    idle = window.setTimeout(() => rail.classList.remove('busy'), LINGER_MS);
  };
  // What is in the panel can grow while the panel itself stays as high as it may be.
  const sizes = new ResizeObserver(measure);
  const observe = (): void => {
    sizes.disconnect();
    sizes.observe(node);
    for (const child of node.children) if (child !== rail) sizes.observe(child);
  };
  const parts = new MutationObserver(observe);
  parts.observe(node, { childList: true });
  observe();

  let from: { y: number; top: number } | null = null;
  bar.onpointerdown = (event) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    event.preventDefault();
    from = { y: event.clientY, top: node.scrollTop };
    bar.setPointerCapture(event.pointerId);
  };
  bar.onpointermove = (event) => { if (from && room > 0) node.scrollTop = from.top + (event.clientY - from.y) * more / room; };
  bar.onpointerup = bar.onpointercancel = () => { from = null; };
  node.addEventListener('scroll', onScroll, { passive: true });
  return {
    destroy() {
      clearTimeout(idle);
      sizes.disconnect();
      parts.disconnect();
      node.removeEventListener('scroll', onScroll);
      rail.remove();
    },
  };
}
