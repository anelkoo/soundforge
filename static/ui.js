// Effects and controls for theme.css. Classic script (load with defer); everything hangs off window.ui.
// CSP-safe: positions are written with style.setProperty, never with style="" or inline code.
(() => {
  const root = document.documentElement;
  const still = () => root.classList.contains('calm');
  const vars = (el, values) => { for (const key in values) el.style.setProperty('--' + key, values[key]); };
  const save = (key, value) => { try { localStorage.setItem(key, value); } catch { /* not remembered */ } };

  // Switches: <button class="switch" role="switch" data-switch="dark|calm">
  const switches = () => document.querySelectorAll('[data-switch]');
  const sync = () => switches().forEach(s => s.setAttribute('aria-checked',
    String(root.classList.contains(s.dataset.switch))));
  document.addEventListener('click', event => {
    const button = event.target.closest('[data-switch]');
    if (!button) return;
    if (button.dataset.switch === 'dark') save('theme', root.classList.toggle('dark') ? 'dark' : 'light');
    else {
      // Entrance animations already ran: do not replay them when effects come back.
      document.querySelectorAll('.fade-in, .new').forEach(el => el.classList.remove('fade-in', 'new'));
      save('calm', root.classList.toggle('calm') ? '1' : '0');
      requestAnimationFrame(pills);
    }
    sync();
  });

  // Pointer glow: one update per frame, only for panels on screen.
  let pointer = null;
  addEventListener('pointermove', event => {
    if (still()) return;
    if (!pointer) requestAnimationFrame(() => {
      for (const el of document.querySelectorAll('.glow')) {
        const box = el.getBoundingClientRect();
        if (box.bottom < 0 || box.top > innerHeight) continue;
        vars(el, { mx: `${pointer.clientX - box.left}px`, my: `${pointer.clientY - box.top}px` });
      }
      pointer = null;
    });
    pointer = event;
  }, { passive: true });

  // Follow the system as long as nothing was chosen by hand.
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', event => {
    try { if (localStorage.getItem('theme')) return; } catch { /* storage blocked */ }
    root.classList.toggle('dark', event.matches);
    sync();
  });

  matchMedia('(prefers-reduced-motion: reduce), (prefers-reduced-transparency: reduce)').addEventListener('change', event => {
    try { if (localStorage.getItem('calm') !== null) return; } catch { /* storage blocked */ }
    root.classList.toggle('calm', event.matches);
    sync(); pills();
  });

  // Sliding pill in .nav and .tabs, under the [aria-current] / [aria-selected="true"] child.
  function pills() {
    for (const bar of document.querySelectorAll('.nav, .tabs')) {
      const active = bar.querySelector('[aria-current], [aria-selected="true"]');
      let pill = bar.querySelector('.pill');
      if (!pill) { pill = document.createElement('span'); pill.className = 'pill'; pill.setAttribute('aria-hidden', 'true'); bar.append(pill); }
      pill.hidden = !active;
      if (active) vars(pill, { x: `${active.offsetLeft}px`, y: `${active.offsetTop}px`, w: `${active.offsetWidth}px`, h: `${active.offsetHeight}px` });
    }
  }
  addEventListener('resize', pills);

  // Counting numbers: <span data-count="128">128</span>
  function count(el) {
    const target = Number(el.dataset.count);
    if (still() || !Number.isFinite(target)) { el.textContent = el.dataset.count; return; }
    const start = performance.now();
    const step = now => {
      const t = Math.min(1, (now - start) / 900);
      if (t === 1) { el.textContent = el.dataset.count; return; }
      el.textContent = Math.round(target * (1 - (1 - t) ** 3));
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  // Native <dialog>: [data-open="id"] opens, [data-close] closes, Esc animates out too.
  function close(dialog) {
    if (still()) return dialog.close();
    dialog.classList.add('closing');
    const done = () => { if (dialog.classList.contains('closing')) dialog.close(); };
    Promise.allSettled(dialog.getAnimations().map(a => a.finished)).then(done);
    setTimeout(done, 300); // hidden windows pause animations: never leave the dialog stuck
  }
  document.addEventListener('click', event => {
    const opener = event.target.closest('[data-open]');
    if (opener) document.getElementById(opener.dataset.open)?.showModal();
    const closer = event.target.closest('[data-close]');
    if (closer) close(closer.closest('dialog'));
  });
  // Capture phase: cancel and close do not bubble, and dialogs added later need them too.
  document.addEventListener('cancel', event => {
    if (event.target.tagName === 'DIALOG') { event.preventDefault(); close(event.target); }
  }, true);
  document.addEventListener('close', event => event.target.classList.remove('closing'), true);

  // The live region exists before the first message, otherwise screen readers can miss it.
  const region = document.createElement('div');
  region.className = 'toasts';
  region.setAttribute('role', 'status');
  document.body.append(region);

  function toast(message) {
    const item = document.createElement('p');
    item.className = 'toast';
    item.textContent = message;
    region.append(item);
    setTimeout(() => item.remove(), 4000);
  }

  // Appends to a console <pre>. Text only, never HTML. Follows the end unless the user scrolled up.
  function log(pre, line, cls = /\b(ERROR|FATAL|Exception)\b/.test(line) ? 'err' : /\bWARN/.test(line) ? 'warn' : '') {
    const stick = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 20;
    const span = document.createElement('span');
    span.textContent = line;
    span.className = `new ${cls}`.trim();
    pre.append(span);
    while (pre.childElementCount > 3000) pre.firstElementChild.remove();
    if (stick) pre.scrollTop = pre.scrollHeight;
  }

  // Endless background motion only while the window is in front.
  const idle = () => root.classList.toggle('idle', document.hidden || !document.hasFocus());
  addEventListener('blur', idle); addEventListener('focus', idle); document.addEventListener('visibilitychange', idle);
  idle();

  // Weak hardware: count frames shortly after load (idle, not under load) and fall back to the plain view when they stutter.
  // A choice made with the switch always wins.
  function checkSpeed() {
    try { if (localStorage.getItem('calm') !== null) return; } catch { /* storage blocked */ }
    if (still()) return;
    const gaps = [];
    let last = performance.now();
    const frame = now => {
      gaps.push(now - last); last = now;
      if (gaps.length < 90) return requestAnimationFrame(frame);
      gaps.splice(0, 10); gaps.sort((a, b) => a - b);
      if (gaps[gaps.length >> 1] > 24) { // median above 24 ms: under about 40 fps
        root.classList.add('calm');
        save('perf', Date.now());
        sync(); pills();
        toast('Schlichte Ansicht aktiviert: Dein Gerät kommt mit den Effekten nicht mit. Du kannst sie in den Einstellungen wieder einschalten.');
      }
    };
    requestAnimationFrame(frame);
  }
  const startCheck = () => setTimeout(() => document.visibilityState === 'visible' ? checkSpeed()
    : document.addEventListener('visibilitychange', checkSpeed, { once: true }), 500);
  if (document.readyState === 'complete') startCheck(); else addEventListener('load', startCheck);

  sync();
  pills();
  document.querySelectorAll('[data-count]').forEach(count);

  window.ui = { toast, log, pills, count, close };
})();
