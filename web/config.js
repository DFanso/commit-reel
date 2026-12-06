window.REEL_CONFIG = (function () {
  // Local development talks to a local reel-api and uses Turnstile's always-pass test key.
  var local = location.hostname === "localhost" || location.hostname === "127.0.0.1";
  if (local) {
    return {
      apiBase: "http://127.0.0.1:18080",
      turnstileSiteKey: "1x00000000000000000000AA",
    };
  }
  return {
    apiBase: "https://wrapped-api.dfanso.dev",
    turnstileSiteKey: "0x4AAAAAAGimS5wSkzICVFTL",
  };
})();
