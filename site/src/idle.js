const later = window.requestIdleCallback ?? ((fn) => setTimeout(fn, 50));

/** Runs `jobs` one at a time while the page has nothing better to do. Returns a function that drops the rest. */
export function whenIdle(jobs) {
  const left = [...jobs];
  const next = () => {
    const job = left.shift();
    if (!job) return;
    job();
    later(next);
  };
  later(next);
  return () => { left.length = 0; };
}
