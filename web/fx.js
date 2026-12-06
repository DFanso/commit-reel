// commit-reel visual effects: starfield, pointer tilt and glare on glass cards, and the
// render progress ring. Decoration only: the page works the same without this file.
(function () {
  "use strict";

  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)");
  const finePointer = window.matchMedia("(hover: hover) and (pointer: fine)");

  // ---------- Starfield ----------

  const canvas = document.getElementById("stars");
  const ctx = canvas && canvas.getContext("2d");
  let stars = [];
  let w = 0, h = 0, dpr = 1;
  let px = 0, py = 0;     // pointer offset, -1..1
  let sx = 0, sy = 0;     // eased parallax
  let raf = 0;

  // Mostly white stars, a few tinted to match the nebula.
  const TINTS = ["255,255,255", "255,255,255", "255,255,255", "190,210,255", "214,190,255", "170,240,255"];

  function makeStars() {
    const count = Math.min(420, Math.round((w * h) / 4200));
    stars = [];
    for (let i = 0; i < count; i++) {
      const depth = Math.random(); // 0 = far, 1 = near
      stars.push({
        x: Math.random() * w,
        y: Math.random() * h,
        r: 0.3 + depth * depth * 1.5,
        depth: depth,
        tint: TINTS[(Math.random() * TINTS.length) | 0],
        phase: Math.random() * Math.PI * 2,
        speed: 0.4 + Math.random() * 1.6,
      });
    }
  }

  function resize() {
    if (!ctx) return;
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    w = window.innerWidth;
    h = window.innerHeight;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    canvas.style.width = w + "px";
    canvas.style.height = h + "px";
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    makeStars();
    draw(performance.now());
  }

  function draw(t) {
    ctx.clearRect(0, 0, w, h);
    const still = reduce.matches;
    sx += (px - sx) * 0.05;
    sy += (py - sy) * 0.05;
    for (const s of stars) {
      const shift = 4 + s.depth * 22;
      let x = s.x - sx * shift;
      let y = s.y - sy * shift;
      x = ((x % w) + w) % w;
      y = ((y % h) + h) % h;
      const twinkle = still ? 0.8 : 0.55 + 0.45 * Math.sin(t * 0.001 * s.speed + s.phase);
      const a = (0.25 + s.depth * 0.75) * twinkle;
      ctx.beginPath();
      ctx.fillStyle = "rgba(" + s.tint + "," + a.toFixed(3) + ")";
      ctx.arc(x, y, s.r, 0, Math.PI * 2);
      ctx.fill();
      if (s.r > 1.3) {
        // a soft halo on the nearest stars
        ctx.beginPath();
        ctx.fillStyle = "rgba(" + s.tint + "," + (a * 0.12).toFixed(3) + ")";
        ctx.arc(x, y, s.r * 4, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  function loop(t) {
    draw(t);
    raf = requestAnimationFrame(loop);
  }

  function start() {
    if (!ctx || raf || reduce.matches || document.hidden) return;
    raf = requestAnimationFrame(loop);
  }

  function stop() {
    cancelAnimationFrame(raf);
    raf = 0;
  }

  if (ctx) {
    resize();
    start();
    window.addEventListener("resize", resize);
    document.addEventListener("visibilitychange", function () {
      if (document.hidden) stop(); else start();
    });
    reduce.addEventListener("change", function () {
      stop();
      draw(performance.now());
      start();
    });
    window.addEventListener("pointermove", function (e) {
      px = (e.clientX / w) * 2 - 1;
      py = (e.clientY / h) * 2 - 1;
    }, { passive: true });
  }

  // ---------- Tilt and glare on glass cards ----------
  // Sets --rx/--ry (degrees) and --mx/--my (glare position, %) on [data-tilt] elements.
  // "card" tilts further than "soft".

  const MAX = { card: 9, soft: 3 };

  function bindTilt(el) {
    const max = MAX[el.dataset.tilt] || MAX.soft;
    let frame = 0;
    let last = null;
    function apply() {
      frame = 0;
      if (!last) return;
      const r = el.getBoundingClientRect();
      const x = Math.min(1, Math.max(0, (last.clientX - r.left) / r.width));
      const y = Math.min(1, Math.max(0, (last.clientY - r.top) / r.height));
      el.style.setProperty("--ry", ((x - 0.5) * 2 * max).toFixed(2) + "deg");
      el.style.setProperty("--rx", ((0.5 - y) * 2 * max).toFixed(2) + "deg");
      el.style.setProperty("--mx", (x * 100).toFixed(1) + "%");
      el.style.setProperty("--my", (y * 100).toFixed(1) + "%");
    }
    el.addEventListener("pointermove", function (e) {
      if (reduce.matches || !finePointer.matches || e.pointerType !== "mouse") return;
      last = e;
      el.classList.add("is-tilting");
      if (!frame) frame = requestAnimationFrame(apply);
    });
    el.addEventListener("pointerleave", function () {
      last = null;
      el.classList.remove("is-tilting");
      el.style.removeProperty("--rx");
      el.style.removeProperty("--ry");
      el.style.removeProperty("--mx");
      el.style.removeProperty("--my");
    });
  }

  document.querySelectorAll("[data-tilt]").forEach(bindTilt);

  // ---------- Progress ring ----------
  // app.js writes the percentage into #pct; mirror it into --p for the conic ring.

  const pct = document.getElementById("pct");
  const stage = document.getElementById("stage");
  if (pct && stage && window.MutationObserver) {
    const sync = function () {
      const n = Math.min(100, Math.max(0, parseInt(pct.textContent, 10) || 0));
      stage.style.setProperty("--p", String(n));
    };
    new MutationObserver(sync).observe(pct, { childList: true, characterData: true, subtree: true });
    sync();
  }
})();
