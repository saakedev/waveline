// The pointer carries a small light: the edges of nearby controls catch it.
export function lightEdges() {
  let x = 0;
  let y = 0;
  let waiting = 0;
  const move = (event: PointerEvent) => {
    if (event.pointerType === 'touch') return;
    ({ clientX: x, clientY: y } = event);
    waiting ||= requestAnimationFrame(() => {
      waiting = 0;
      for (const item of document.querySelectorAll<HTMLElement>('.lit')) {
        const box = item.getBoundingClientRect();
        item.style.setProperty('--x', `${(x - box.left).toFixed(0)}px`);
        item.style.setProperty('--y', `${(y - box.top).toFixed(0)}px`);
      }
    });
  };
  addEventListener('pointermove', move, { passive: true });
  return () => { removeEventListener('pointermove', move); cancelAnimationFrame(waiting); };
}
