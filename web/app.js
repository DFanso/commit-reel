// commit-reel frontend: Turnstile-gated job submit, 2 s polling, preview and downloads.
(function () {
  "use strict";

  const CFG = window.REEL_CONFIG;
  const API = CFG.apiBase.replace(/\/+$/, "");
  const POLL_MS = 2000;
  // Phones drop requests when the tab is backgrounded or the network switches, so a
  // poll keeps retrying (backing off to POLL_MAX_MS) and only gives up after this long
  // without a single answer.
  const POLL_MAX_MS = 8000;
  const POLL_GIVE_UP_MS = 3 * 60 * 1000;
  // A submit is retried this many times (after 1 s, then 2 s) when the request fails.
  const SUBMIT_RETRIES = 2;
  const JOB_KEY = "commit-reel-job";
  const SITE_URL = "https://wrapped.dfanso.dev";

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
  let wakePoll = null; // runs the current poll's next tick right away
  // Share: the video is fetched in the background once done, so tapping Share can open
  // the share sheet straight away (iOS refuses a share that waits on a download).
  let shareFile = null;     // File, once fetched
  let shareGen = 0;         // bumps when a new job starts, so a stale fetch is dropped
  let shareLogin = "";

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  // The running job survives a reload (per tab), so a refresh picks it back up.
  function saveJob(job) {
    try {
      if (job) sessionStorage.setItem(JOB_KEY, JSON.stringify(job));
      else sessionStorage.removeItem(JOB_KEY);
    } catch (_) { /* storage blocked: no resume, nothing else breaks */ }
  }

  function loadJob() {
    try {
      const j = JSON.parse(sessionStorage.getItem(JOB_KEY) || "null");
      if (j && typeof j.id === "string" && /^[0-9a-f]{32}$/.test(j.id) && typeof j.login === "string" && typeof j.music === "string") return j;
    } catch (_) { /* ignore */ }
    return null;
  }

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
    shareGen++;
    shareFile = null;
    shareLogin = login;
    $("share").hidden = true;
    $("star-link").hidden = true;
    setShareMsg("");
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
    $("star-link").hidden = false;
    prepareShare(videoUrl);
  }

  // ---------- Share ----------

  function setShareMsg(text) { $("share-msg").textContent = text || ""; }

  function reelYear() {
    const now = new Date();
    return now.getUTCMonth() === 0 ? now.getUTCFullYear() - 1 : now.getUTCFullYear();
  }

  function shareText() {
    return "My " + reelYear() + " year in code \u{1F3AC} Make yours at " + SITE_URL;
  }

  // Can this browser put a video file in the share sheet?
  function canShareFiles() {
    try {
      const probe = new File([new Blob([""], { type: "video/mp4" })], "probe.mp4", { type: "video/mp4" });
      return Boolean(navigator.canShare && navigator.canShare({ files: [probe] }));
    } catch (_) {
      return false;
    }
  }

  function prepareShare(videoUrl) {
    const btn = $("share");
    btn.hidden = false;
    if (!canShareFiles()) {
      btn.disabled = false;
      btn.textContent = navigator.share ? "Share link" : "Copy link";
      return;
    }
    const gen = shareGen;
    btn.disabled = true;
    btn.textContent = "Preparing share…";
    fetch(videoUrl)
      .then((r) => (r.ok ? r.blob() : Promise.reject(new Error(String(r.status)))))
      .then((blob) => {
        if (gen !== shareGen) return;
        shareFile = new File([blob], shareLogin + "-" + reelYear() + ".mp4", { type: "video/mp4" });
        btn.disabled = false;
        btn.textContent = "Share";
      })
      .catch(() => {
        if (gen !== shareGen) return;
        btn.disabled = false; // fall back to sharing the link
        btn.textContent = "Share link";
      });
  }

  async function copyLink() {
    try {
      await navigator.clipboard.writeText(shareText());
      setShareMsg("Link copied. Paste it anywhere.");
    } catch (_) {
      setShareMsg("Share this: " + SITE_URL);
    }
  }

  async function share() {
    setShareMsg("");
    const text = shareText();
    try {
      if (shareFile && navigator.canShare && navigator.canShare({ files: [shareFile] })) {
        await navigator.share({ files: [shareFile], title: "My year in code", text: text });
      } else if (navigator.share) {
        await navigator.share({ title: "My year in code", text: text, url: SITE_URL });
      } else {
        await copyLink();
      }
    } catch (e) {
      if (e && e.name === "AbortError") return; // closed the share sheet
      await copyLink();
    }
  }

  function showError(message) {
    pollGen++; // stop any poll loop
    wakePoll = null;
    saveJob(null);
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
    let failingSince = 0;
    let delay = POLL_MS;
    let timer = null;
    let inFlight = false;
    const schedule = (ms) => {
      clearTimeout(timer);
      timer = setTimeout(tick, ms);
    };
    const tick = async () => {
      if (gen !== pollGen || inFlight) return;
      inFlight = true;
      let res;
      try {
        res = await fetch(API + "/api/jobs/" + encodeURIComponent(id), { cache: "no-store" });
      } catch (_) {
        inFlight = false;
        if (gen !== pollGen) return;
        const now = Date.now();
        if (!failingSince) failingSince = now;
        if (now - failingSince >= POLL_GIVE_UP_MS) return showError(NET_ERROR);
        delay = Math.min(delay * 2, POLL_MAX_MS);
        return schedule(delay);
      }
      inFlight = false;
      if (gen !== pollGen) return;
      failingSince = 0;
      delay = POLL_MS;
      if (!res.ok) return showError(await readError(res));
      let view;
      try { view = await res.json(); } catch (_) { return showError("render failed"); }
      if (gen !== pollGen) return;
      if (applyJob(id, view)) schedule(POLL_MS);
      else { wakePoll = null; if (view.status === "done") saveJob(null); }
    };
    wakePoll = () => { if (gen === pollGen) schedule(0); };
    schedule(POLL_MS);
  }

  // Coming back to the tab (or the network coming back) checks the job straight away
  // instead of waiting out a backed-off timer.
  function onWake() {
    if (document.visibilityState === "visible" && wakePoll) wakePoll();
  }

  async function postJob(body) {
    for (let attempt = 0; ; attempt++) {
      try {
        return await fetch(API + "/api/jobs", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: body,
        });
      } catch (_) {
        // The server returns an existing job before checking the Turnstile token, so
        // resending the same body is safe even if the first attempt got through.
        if (attempt >= SUBMIT_RETRIES) return null;
        await sleep(1000 * (attempt + 1));
      }
    }
  }

  // "@name", "github.com/name" and a pasted profile or repo URL all mean "name".
  function cleanLogin(value) {
    const v = value.trim();
    const m = v.match(/^(?:https?:\/\/)?(?:www\.)?github\.com\/([^\/?#\s]+)(?:[\/?#].*)?$/i);
    return (m ? m[1] : v).replace(/^@/, "");
  }

  async function submit(e) {
    e.preventDefault();
    if (sending || !token) return;
    const login = cleanLogin(loginInput.value);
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
    const res = await postJob(body);
    // A token is single use: always ask for a fresh one after a POST, success or not.
    resetTurnstile();
    sending = false;
    setFormMsg("");

    if (!res) return showError(NET_ERROR);
    if (!res.ok) return showError(await readError(res));
    let view;
    try { view = await res.json(); } catch (_) { return showError("render failed"); }
    resetJobPanel(login, music);
    if (applyJob(view.id, view)) {
      saveJob({ id: view.id, login: login, music: music });
      poll(view.id);
    }
  }

  // Picks up a job this tab was waiting on before a reload.
  function resumeJob() {
    const job = loadJob();
    if (!job) return;
    resetJobPanel(job.login, job.music);
    showQueued(1);
    poll(job.id);
    wakePoll();
  }

  // ---------- Turnstile (explicit render) ----------

  function resetTurnstile() {
    token = null;
    if (window.turnstile && widgetId !== null) window.turnstile.reset(widgetId);
    updateSubmit();
  }

  window.onReelTurnstileLoad = function () {
    // The flexible widget needs at least 300 px; tiny phones get the compact one instead.
    const slot = $("turnstile");
    const compact = slot.clientWidth < 300;
    slot.classList.toggle("is-compact", compact);
    widgetId = window.turnstile.render("#turnstile", {
      sitekey: CFG.turnstileSiteKey,
      theme: "dark",
      size: compact ? "compact" : "flexible", // flexible fills the form width (min 300 px)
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
  $("share").addEventListener("click", share);
  loginInput.addEventListener("input", function () {
    if (formMsg.classList.contains("is-error")) { setFormMsg(""); updateSubmit(); }
    loginInput.removeAttribute("aria-invalid");
  });
  document.addEventListener("visibilitychange", onWake);
  window.addEventListener("online", onWake);
  window.addEventListener("pageshow", onWake);
  setState("idle");
  updateSubmit();
  resumeJob();
  loadTurnstile();
})();
