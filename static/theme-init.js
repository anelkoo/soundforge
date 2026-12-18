// Classic script in <head>: no flash, and CSP script-src 'self' stays intact.
// Without a saved choice the system decides: colour scheme, and plain view for reduced motion or transparency.
(() => {
  let theme = null, calm = null;
  try { theme = localStorage.getItem("theme") ?? "dark"; localStorage.setItem("theme", theme); calm = localStorage.getItem("calm"); } catch { theme = "dark"; }
  // Weak or frugal devices start plain; ui.js measures the rest and remembers a failed test for a week.
  let slow = false;
  try { slow = Date.now() - Number(localStorage.getItem('perf')) < 6048e5; } catch { /* storage blocked */ }
  slow ||= navigator.connection?.saveData === true || navigator.deviceMemory <= 2;
  const dark = theme ? theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
  document.documentElement.classList.toggle('dark', dark);
  document.documentElement.classList.toggle('calm', calm ? calm === '1'
    : slow || matchMedia('(prefers-reduced-motion: reduce), (prefers-reduced-transparency: reduce)').matches);
})();
