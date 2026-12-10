// Taquilla course website: progress, quizzes, code tools, search.
// Plain JavaScript, no build step. Progress is kept in localStorage.
(() => {
  'use strict';

  const STORE = 'taquilla:progress';
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
  const load = () => { try { return JSON.parse(localStorage.getItem(STORE)) || {}; } catch { return {}; } };
  const save = (state) => { try { localStorage.setItem(STORE, JSON.stringify(state)); } catch { /* private mode */ } };
  const course = JSON.parse(($('#course') || {}).textContent || '[]');
  const snippets = JSON.parse(($('#snippets') || {}).textContent || '[]');
  const page = document.body.dataset.page;

  // ---------- Theme ----------
  const applyTheme = () => {
    const dark = document.documentElement.dataset.theme === 'dark' ||
      (!document.documentElement.dataset.theme && matchMedia('(prefers-color-scheme: dark)').matches);
    if (dark) document.documentElement.dataset.theme = 'dark';
    const light = $('#hljs-light'), darkCss = $('#hljs-dark');
    if (light && darkCss) { light.disabled = dark; darkCss.disabled = !dark; }
  };
  applyTheme();
  $('.theme')?.addEventListener('click', () => {
    const next = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = next;
    try { localStorage.setItem('taquilla:theme', next); } catch { /* ignore */ }
    applyTheme();
    renderMermaid(true);
  });
  $('.burger')?.addEventListener('click', () => document.body.classList.toggle('nav-open'));

  // ---------- Syntax highlighting ----------
  const highlight = (el) => { if (window.hljs) window.hljs.highlightElement(el); };
  const highlightAll = () => $$('pre code[class*="language-"]').forEach(highlight);
  if (window.hljs) highlightAll(); else window.addEventListener('load', highlightAll);

  // ---------- Progress ----------
  const chapterProgress = (state, ch) => {
    const total = ch.checks + ch.quizzes;
    if (!total) return 0;
    let done = 0;
    for (let i = 1; i <= ch.checks; i++) if (state[`${ch.key}:${i}`]) done++;
    for (let i = 1; i <= ch.quizzes; i++) if (state[`${ch.key}:quiz${i}`] === 'pass') done++;
    return done / total;
  };
  const refreshProgress = () => {
    const state = load();
    let sum = 0;
    for (const ch of course) {
      const p = chapterProgress(state, ch);
      sum += p;
      const stateName = p >= 1 ? 'done' : p > 0 ? 'started' : '';
      $$(`[data-key="${ch.key}"]`).forEach((el) => {
        if (el.matches('.sidebar a')) el.dataset.state = stateName;
        if (el.matches('.card')) el.style.setProperty('--p', `${Math.round(p * 100)}%`);
      });
      if (ch.key === page) {
        const label = $('.chapter-progress');
        if (label) label.textContent = p > 0 ? `✓ ${Math.round(p * 100)} % completado` : '';
      }
    }
    const mapLabel = $('.map-progress');
    if (mapLabel && course.length) {
      mapLabel.textContent = `Tu progreso: ${Math.round((sum / course.length) * 100)} % del curso. ` +
        'Se guarda en este navegador al marcar la autoevaluación y acertar los cuestionarios.';
    }
  };
  $$('.selfcheck').forEach((box) => {
    const state = load();
    box.checked = !!state[box.dataset.key];
    box.addEventListener('change', () => {
      const s = load();
      if (box.checked) s[box.dataset.key] = true; else delete s[box.dataset.key];
      save(s);
      refreshProgress();
    });
  });

  // ---------- Quizzes ----------
  $$('.quiz').forEach((quiz) => {
    const questions = $$('.question', quiz);
    const score = $('.quiz-score', quiz);
    const evaluate = () => {
      const answered = questions.filter((q) => q.dataset.result);
      const right = answered.filter((q) => q.dataset.result === 'right').length;
      if (answered.length) score.textContent = `${right} de ${questions.length} correctas`;
      if (answered.length === questions.length) {
        const s = load();
        s[quiz.dataset.key] = right === questions.length ? 'pass' : 'fail';
        save(s);
        refreshProgress();
      }
    };
    questions.forEach((q) => {
      $('.check', q).addEventListener('click', () => {
        const options = $$('.option', q);
        let ok = true;
        options.forEach((o) => {
          const chosen = $('input', o).checked;
          const correct = o.dataset.ok === 'true';
          o.classList.toggle('right', correct && chosen);
          o.classList.toggle('wrong', chosen && !correct);
          if (chosen !== correct) ok = false;
          if (!chosen && correct && !ok) o.classList.add('right');
        });
        if (!ok) options.forEach((o) => { if (o.dataset.ok === 'true') o.classList.add('right'); });
        q.dataset.result = ok ? 'right' : 'wrong';
        const exp = $('.explanation', q);
        exp.hidden = false;
        if (!exp.dataset.prefixed) {
          exp.dataset.prefixed = '1';
          exp.insertAdjacentHTML('afterbegin', `<strong>${ok ? '✓ Correcto.' : '✗ No exactamente.'}</strong> `);
        } else {
          exp.firstElementChild.textContent = ok ? '✓ Correcto.' : '✗ No exactamente.';
        }
        evaluate();
      });
    });
  });

  // ---------- Code tools: copy, run in the Rust Playground ----------
  const playgroundCode = (code) => (/\bfn\s+main\s*\(/.test(code) ? code : `fn main() {\n${code}\n}`);
  const playgroundUrl = (code) =>
    `https://play.rust-lang.org/?version=stable&mode=debug&edition=2024&code=${encodeURIComponent(playgroundCode(code))}`;

  $$('.code-block').forEach((block) => {
    const code = $('code', block).textContent;
    const tools = document.createElement('div');
    tools.className = 'code-tools';
    const copy = document.createElement('button');
    copy.type = 'button';
    copy.textContent = 'Copiar';
    copy.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText(code); copy.textContent = '¡Copiado!'; } catch { copy.textContent = 'Error'; }
      setTimeout(() => { copy.textContent = 'Copiar'; }, 1400);
    });
    tools.append(copy);
    if (block.dataset.mode) {
      const open = document.createElement('a');
      open.href = playgroundUrl(code);
      open.target = '_blank';
      open.rel = 'noopener';
      open.textContent = 'Playground';
      const run = document.createElement('button');
      run.type = 'button';
      run.className = 'run';
      run.textContent = block.dataset.mode === 'compile_fail' ? '▶ Ver el error' : '▶ Ejecutar';
      run.addEventListener('click', () => runOnPlayground(block, code, run));
      tools.append(open, run);
    }
    block.append(tools);
  });

  async function runOnPlayground(block, code, button) {
    let out = $('.output', block);
    if (!out) { out = document.createElement('div'); out.className = 'output'; block.append(out); }
    out.classList.remove('err');
    out.innerHTML = '<span class="label">Compilando en play.rust-lang.org…</span>';
    button.disabled = true;
    try {
      const res = await fetch('https://play.rust-lang.org/evaluate.json', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ version: 'stable', optimize: '0', edition: '2024', code: playgroundCode(code) }),
      });
      const data = await res.json();
      const failed = !!data.error;
      out.classList.toggle('err', failed);
      out.innerHTML = `<span class="label">${failed ? 'Salida del compilador' : 'Salida del programa'}</span>`;
      out.append(document.createTextNode(failed ? data.error : (data.result || '(sin salida)')));
    } catch {
      out.classList.add('err');
      out.innerHTML = '<span class="label">No se pudo contactar con el Playground</span>Usa el botón «Playground» para abrirlo en una pestaña nueva.';
    } finally {
      button.disabled = false;
    }
  }

  // ---------- Expand code links in place ----------
  $$('button.peek').forEach((btn) => {
    btn.setAttribute('aria-expanded', 'false');
    btn.addEventListener('click', () => {
      const id = btn.dataset.snip;
      const host = btn.closest('p, li, td, .callout') || btn.parentElement;
      const existing = host.nextElementSibling?.matches(`.snippet[data-snip="${id}"]`) ? host.nextElementSibling : null;
      if (existing) { existing.remove(); btn.setAttribute('aria-expanded', 'false'); return; }
      const s = snippets[Number(id)];
      if (!s) return;
      const box = document.createElement('div');
      box.className = 'snippet';
      box.dataset.snip = id;
      const head = document.createElement('div');
      head.className = 'snippet-head';
      head.innerHTML = `<span></span><a href="${s.url}" target="_blank" rel="noopener">Abrir en GitHub ↗</a>`;
      head.firstChild.textContent = `${s.path} · líneas ${s.start}–${s.end}`;
      const pre = document.createElement('pre');
      const codeEl = document.createElement('code');
      codeEl.className = `language-${s.lang}`;
      codeEl.textContent = s.code;
      pre.append(codeEl);
      box.append(head, pre);
      if (host.tagName === 'TD') host.append(box); else host.after(box);
      highlight(codeEl);
      // Line numbers after highlighting.
      const lines = codeEl.innerHTML.split('\n');
      codeEl.innerHTML = lines.map((l, i) => `<span class="ln">${s.start + i}</span>${l}`).join('\n');
      btn.setAttribute('aria-expanded', 'true');
    });
  });

  // ---------- Table of contents scroll-spy ----------
  const tocLinks = $$('.toc a');
  if (tocLinks.length) {
    const targets = tocLinks
      .map((a) => [document.getElementById(decodeURIComponent(a.hash.slice(1))), a])
      .filter(([h]) => h);
    let ticking = false;
    const spy = () => {
      ticking = false;
      let current = targets[0];
      for (const t of targets) { if (t[0].getBoundingClientRect().top < 110) current = t; else break; }
      tocLinks.forEach((a) => a.classList.toggle('current', current && a === current[1]));
    };
    window.addEventListener('scroll', () => { if (!ticking) { ticking = true; requestAnimationFrame(spy); } }, { passive: true });
    spy();
  }

  // ---------- Mermaid diagrams ----------
  let mermaidModule = null;
  async function renderMermaid(rerender = false) {
    const nodes = $$('pre.mermaid');
    if (!nodes.length) return;
    if (!mermaidModule) {
      mermaidModule = (await import('https://cdn.jsdelivr.net/npm/mermaid@11/dist/mermaid.esm.min.mjs')).default;
    }
    const dark = document.documentElement.dataset.theme === 'dark';
    mermaidModule.initialize({ startOnLoad: false, theme: dark ? 'dark' : 'default' });
    nodes.forEach((n) => {
      if (!n.dataset.source) n.dataset.source = n.textContent;
      if (rerender) { n.removeAttribute('data-processed'); n.textContent = n.dataset.source; }
    });
    await mermaidModule.run({ nodes });
  }
  renderMermaid().catch(() => { /* offline: diagrams stay as text */ });

  // ---------- Search ----------
  const input = $('.search input');
  const results = $('.search .results');
  let index = null;
  let selected = -1;
  const normalize = (s) => s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');
  const escapeHtml = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  async function ensureIndex() {
    if (index) return index;
    const res = await fetch('search-index.json');
    index = (await res.json()).map((e) => ({ ...e, n: normalize(`${e.heading} ${e.text}`), h: normalize(e.heading) }));
    return index;
  }
  function excerpt(text, term) {
    const n = normalize(text);
    const at = n.indexOf(term);
    const from = Math.max(0, at - 50);
    const raw = text.slice(from, from + 160);
    const safe = escapeHtml(raw);
    if (at < 0) return safe;
    const re = new RegExp(term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'i');
    return safe.replace(re, (m) => `<mark>${m}</mark>`);
  }
  async function search() {
    const q = normalize(input.value.trim());
    if (q.length < 2) { results.hidden = true; return; }
    const data = await ensureIndex();
    const terms = q.split(/\s+/);
    const hits = data
      .map((e) => ({ e, score: terms.every((t) => e.n.includes(t)) ? terms.reduce((a, t) => a + (e.h.includes(t) ? 5 : 1), 0) : 0 }))
      .filter((h) => h.score > 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, 12);
    selected = -1;
    results.innerHTML = hits.length
      ? hits.map(({ e }) => `<a href="${e.url}">${escapeHtml(e.heading || e.page)}<small>${escapeHtml(e.page)}</small><small>${excerpt(e.text, terms[0])}</small></a>`).join('')
      : '<a>Sin resultados</a>';
    results.hidden = false;
  }
  if (input) {
    input.addEventListener('input', search);
    input.addEventListener('keydown', (ev) => {
      const items = $$('a', results);
      if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
        ev.preventDefault();
        selected = (selected + (ev.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
        items.forEach((a, i) => a.classList.toggle('sel', i === selected));
      } else if (ev.key === 'Enter' && items[Math.max(selected, 0)]?.href) {
        location.href = items[Math.max(selected, 0)].href;
      } else if (ev.key === 'Escape') {
        results.hidden = true;
        input.blur();
      }
    });
    document.addEventListener('keydown', (ev) => {
      if (ev.key === '/' && document.activeElement !== input && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) {
        ev.preventDefault();
        input.focus();
      }
    });
    document.addEventListener('click', (ev) => { if (!ev.target.closest('.search')) results.hidden = true; });
  }

  refreshProgress();
})();
