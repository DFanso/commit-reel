// commit-reel frontend.
// MOCKUP PHASE: renders a fixed state from ?state=idle|queued|rendering|done|error
// with fake data. API wiring (Turnstile, POST, polling) replaces the mock block below.
(function () {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const STEPS = ["idle", "queued", "rendering", "done"];
  const MUSIC_NAMES = { techno: "Techno", acoustic: "Acoustic", lofi: "Lo-fi", off: "No" };

  // Plain-language next step for each API error string (shown under the verbatim message).
  const ERROR_HINTS = {
    "user not found": "Check the spelling of the username, then try again.",
    "busy, try again in a few minutes": "The render queue is full right now.",
    "too many renders from your network, try again later": "Your network has hit the render limit for now.",
    "verification failed, please retry": "The verification check did not go through.",
    "job not found or expired": "Finished reels are kept for a limited time. Start a new one.",
  };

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

  function showJob(login, music) {
    $("job-login").textContent = "@" + login;
    $("job-music").textContent = MUSIC_NAMES[music] || music;
  }

  function showQueued(position) {
    setState("queued");
    $("queue-pos").textContent = String(position);
    $("queue-text").textContent = "Position " + position + " in queue";
    const row = $("queue-row");
    row.replaceChildren();
    for (let i = 1; i <= Math.min(position, 12); i++) {
      const b = document.createElement("span");
      if (i === position) b.className = "is-you";
      row.appendChild(b);
    }
  }

  function showPoster(url) {
    $("job-poster").hidden = false;
    $("job-poster-wait").hidden = true;
    $("poster-img").src = url;
    $("dl-poster").href = url;
  }

  function showRendering(progress, posterUrl) {
    setState("rendering");
    const pct = Math.round(progress * 100);
    $("pct").textContent = String(pct);
    const meter = $("meter");
    meter.setAttribute("aria-valuenow", String(pct));
    meter.replaceChildren();
    const on = Math.round(progress * 12);
    for (let i = 0; i < 12; i++) {
      const b = document.createElement("span");
      if (i < on) b.className = "is-on";
      meter.appendChild(b);
    }
    if (posterUrl) showPoster(posterUrl);
  }

  function showDone(videoUrl, posterUrl) {
    setState("done");
    showPoster(posterUrl);
    $("video").poster = posterUrl;
    $("video").src = videoUrl;
    $("dl-video").href = videoUrl;
    $("dl-video").hidden = false;
  }

  function showError(message, login) {
    setState("error");
    $("error-msg").textContent = message;
    $("error-hint").textContent = ERROR_HINTS[message] || "Something went wrong with this render.";
    $("submit").textContent = "Try again";
    if (login) $("login").value = login;
  }

  // ---------- MOCKUP ONLY ----------
  const params = new URLSearchParams(location.search);
  const state = params.get("state") || "idle";
  if (params.has("bare")) document.body.classList.add("bare");

  const MOCK = {
    login: "DFanso",
    music: "techno",
    position: 3,
    progress: 0.62,
    poster: "mock/poster.png",
    video: "mock/clip.mp4",
  };
  const MOCK_ERRORS = {
    notfound: "user not found",
    busy: "busy, try again in a few minutes",
    ratelimit: "too many renders from your network, try again later",
    verify: "verification failed, please retry",
    expired: "job not found or expired",
  };

  showJob(MOCK.login, MOCK.music);
  switch (state) {
    case "queued": showQueued(MOCK.position); break;
    case "rendering": showRendering(MOCK.progress, params.get("poster") === "0" ? null : MOCK.poster); break;
    case "done": showDone(MOCK.video, MOCK.poster); break;
    case "error": showError(MOCK_ERRORS[params.get("err")] || MOCK_ERRORS.notfound, MOCK.login); break;
    default: setState("idle");
  }

  const nav = $("mock-switch");
  ["idle", "queued", "rendering", "done", "error"].forEach((s) => {
    const a = document.createElement("a");
    a.href = "?state=" + s;
    a.textContent = s;
    if (s === state) a.setAttribute("aria-current", "page");
    nav.appendChild(a);
  });

  $("form").addEventListener("submit", (e) => e.preventDefault());
})();
