// commit-reel frontend: Turnstile-gated job submit, 2 s polling, preview and downloads.
(function () {
  "use strict";

  const CFG = window.REEL_CONFIG;
  const API = CFG.apiBase.replace(/\/+$/, "");
  const POLL_MS = 2000;
  const MAX_POLL_NET_ERRORS = 5;

  const $ = (id) => document.getElementById(id);
  const STEPS = ["idle", "queued", "rendering", "done"];
  const MUSIC_NAMES = { techno: "Techno", acoustic: "Acoustic", lofi: "Lo-fi", off: "No" };
  const LOGIN_RE = /^[A-Za-z0-9](?:-?[A-Za-z0-9])*$/;

  const NET_ERROR = "could not reach the server";
  // Plain-language next step for each API error string (shown under the verbatim message).
  const ERROR_HINTS = {
    "user not found": "Check the spelling of the username, then try again.",
    "busy, try again in a few minutes": "The render queue is full right now.",
    "too many renders from your network, try again later": "Your network has hit the render limit for now.",
    "verification failed, please retry": "The verification check did not go through.",
    "job not found or expired": "Finished reels are kept for a limited time. Start a new one.",
    "render failed": "The render did not finish. Try again in a moment.",
    "invalid username": "GitHub usernames use letters, numbers and single hyphens.",
    [NET_ERROR]: "Check your connection, then try again.",
  };

  const form = $("form");
  const loginInput = $("login");
  const submitBtn = $("submit");
  const formMsg = $("form-msg");

  let widgetId = null;
  let token = null;
  let sending = false;
  let pollGen = 0;
  let posterShown = false;
  let videoShown = false;

  // ---------- Rendering of states ----------

  function setState(state) {
    document.body.dataset.state = state;
    const idx = STEPS.indexOf(state === "error" ? "idle" : state);
    document.querySelectorAll(".steps li").forEach((li, i) => {
      li.classList.toggle("is-past", i < idx);
      li.classList.toggle("is-now", i === idx);
      if (i === idx) li.setAttribute("aria-current", "step");
      else li.removeAttribute("aria-current");
    });
  }

  function setFormMsg(text, isError) {
    formMsg.textContent = text || "";
    formMsg.classList.toggle("is-error", Boolean(isError));
  }

  function updateSubmit() {
    submitBtn.disabled = sending || !token;
    if (!sending && !token && widgetId !== null) setFormMsg("Complete the check above to continue.");
    else if (!sending && token && !formMsg.classList.contains("is-error")) setFormMsg("");
  }

  function resetJobPanel(login, music) {
    $("job-login").textContent = "@" + login;
    $("job-music").textContent = MUSIC_NAMES[music] || music;
    $("job-poster").hidden = true;
    $("job-poster-wait").hidden = false;
    $("poster-img").removeAttribute("src");
    $("dl-video").hidden = true;
    const video = $("video");
    video.removeAttribute("src");
    video.removeAttribute("poster");
    video.load();
    posterShown = false;
    videoShown = false;
  }

  function showQueued(position) {
    setState("queued");
    const pos = Math.max(1, position || 1);
    $("queue-pos").textContent = String(pos);
    $("queue-text").textContent = "Position " + pos + " in queue";
    const row = $("queue-row");
    row.replaceChildren();
    for (let i = 1; i <= Math.min(pos, 12); i++) {
      const b = document.createElement("span");
      if (i === pos) b.className = "is-you";
      row.appendChild(b);
    }
  }

  function showPoster(url) {
    if (posterShown) return;
    posterShown = true;
    $("poster-img").src = url;
    $("dl-poster").href = url;
    $("job-poster-wait").hidden = true;
    $("job-poster").hidden = false;
  }

  function showRendering(progress) {
    setState("rendering");
    const p = Math.min(1, Math.max(0, progress || 0));
    const pct = Math.round(p * 100);
    $("pct").textContent = String(pct);
    const meter = $("meter");
    meter.setAttribute("aria-valuenow", String(pct));
    meter.replaceChildren();
    const on = Math.round(p * 12);
    for (let i = 0; i < 12; i++) {
      const b = document.createElement("span");
      if (i < on) b.className = "is-on";
      meter.appendChild(b);
    }
  }

  function showDone(videoUrl, posterUrl) {
    setState("done");
    showPoster(posterUrl);
    if (videoShown) return;
    videoShown = true;
    const video = $("video");
    video.poster = posterUrl;
    video.src = videoUrl;
    $("dl-video").href = videoUrl;
    $("dl-video").hidden = false;
  }

  function showError(message) {
    pollGen++; // stop any poll loop
    setState("error");
    $("error-msg").textContent = message;
    $("error-hint").textContent = ERROR_HINTS[message] || "Something went wrong with this render.";
    submitBtn.textContent = "Try again";
    setFormMsg("");
    updateSubmit();
  }

  // ---------- API ----------

  async function readError(res) {
    try {
      const body = await res.json();
      if (body && typeof body.error === "string" && body.error) return body.error;
    } catch (_) { /* not JSON */ }
    return "request failed (" + res.status + ")";
  }

  function applyJob(id, view) {
    const base = API + "/api/jobs/" + encodeURIComponent(id);
    if (view.poster_ready) showPoster(base + "/poster");
    switch (view.status) {
      case "queued": showQueued(view.position); return true;
      case "rendering": showRendering(view.progress); return true;
      case "done": showDone(base + "/video", base + "/poster"); return false;
      case "failed": showError(view.error || "render failed"); return false;
      default: showError("render failed"); return false;
    }
  }

  function poll(id) {
    const gen = ++pollGen;
    let netErrors = 0;
    const tick = async () => {
      if (gen !== pollGen) return;
      let res;
      try {
        res = await fetch(API + "/api/jobs/" + encodeURIComponent(id), { cache: "no-store" });
      } catch (_) {
        if (gen !== pollGen) return;
        if (++netErrors >= MAX_POLL_NET_ERRORS) return showError(NET_ERROR);
        return void setTimeout(tick, POLL_MS);
      }
      if (gen !== pollGen) return;
      netErrors = 0;
      if (!res.ok) return showError(await readError(res));
      let view;
      try { view = await res.json(); } catch (_) { return showError("render failed"); }
      if (gen !== pollGen) return;
      if (applyJob(id, view)) setTimeout(tick, POLL_MS);
    };
    setTimeout(tick, POLL_MS);
  }

  async function submit(e) {
    e.preventDefault();
    if (sending || !token) return;
    const login = loginInput.value.trim().replace(/^@/, "");
    const music = (form.querySelector('input[name="music"]:checked') || {}).value || "techno";
    if (!LOGIN_RE.test(login) || login.length > 39) {
      setFormMsg("Enter a GitHub username: letters, numbers and single hyphens.", true);
      loginInput.setAttribute("aria-invalid", "true");
      loginInput.focus();
      return;
    }
    loginInput.removeAttribute("aria-invalid");
    setFormMsg("Sending…");
    sending = true;
    updateSubmit();

    const body = JSON.stringify({ login: login, music: music, turnstile_token: token });
    let res = null;
    let netFailed = false;
    try {
      res = await fetch(API + "/api/jobs", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: body,
      });
    } catch (_) {
      netFailed = true;
    }
    // A token is single use: always ask for a fresh one after a POST, success or not.
    resetTurnstile();
    sending = false;
    setFormMsg("");

    if (netFailed) return showError(NET_ERROR);
    if (!res.ok) return showError(await readError(res));
    let view;
    try { view = await res.json(); } catch (_) { return showError("render failed"); }
    resetJobPanel(login, music);
    if (applyJob(view.id, view)) poll(view.id);
  }

  // ---------- Turnstile (explicit render) ----------

  function resetTurnstile() {
    token = null;
    if (window.turnstile && widgetId !== null) window.turnstile.reset(widgetId);
    updateSubmit();
  }

  window.onReelTurnstileLoad = function () {
    widgetId = window.turnstile.render("#turnstile", {
      sitekey: CFG.turnstileSiteKey,
      theme: "dark",
      size: "flexible", // fills the form width (min 300 px) instead of a fixed 300 px box
      callback: function (t) { token = t; updateSubmit(); },
      "expired-callback": function () { token = null; updateSubmit(); },
      "error-callback": function () {
        token = null;
        updateSubmit();
        setFormMsg("The verification check hit a problem. It will retry on its own.", true);
      },
    });
    updateSubmit();
  };

  function loadTurnstile() {
    const s = document.createElement("script");
    s.src = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit&onload=onReelTurnstileLoad";
    s.onerror = function () {
      setFormMsg("The verification check could not load. Check your connection and reload the page.", true);
    };
    document.head.appendChild(s);
  }

  // ---------- Boot ----------

  (function setYear() {
    const now = new Date();
    const y = now.getUTCMonth() === 0 ? now.getUTCFullYear() - 1 : now.getUTCFullYear();
    const yy = String(y);
    $("slide-year").replaceChildren(yy.slice(0, 2), document.createElement("br"), yy.slice(2));
  })();

  form.addEventListener("submit", submit);
  loginInput.addEventListener("input", function () {
    if (formMsg.classList.contains("is-error")) { setFormMsg(""); updateSubmit(); }
    loginInput.removeAttribute("aria-invalid");
  });
  setState("idle");
  updateSubmit();
  loadTurnstile();
})();
