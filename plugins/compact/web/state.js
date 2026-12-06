// Mirror the page's preferences and drafts to the Compact program, which keeps them in the plugin's data folder:
// the web view itself keeps nothing between runs.
(() => {
  const nativeGet = Storage.prototype.getItem, nativeSet = Storage.prototype.setItem;
  const nativeRemove = Storage.prototype.removeItem;
  const known = (key) => key.startsWith("compact.") || key.startsWith("dusk.chat.") || ["dusk.theme", "dusk.workbench.models"].includes(key) || ["folded", "sectionsFolded", "next", "noside"].includes(key);
  const dictionary = new Set(["compact.drafts", "compact.draftImages", "compact.draftFiles", "compact.seen"]);
  const saved = window.compactSavedState || {};
  const values = { ...saved };
  let pending = {}, timer = 0, flight = null, sending = null, lastError = "", seq = 0;
  const client = Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, "0")).join("");
  const report = () => window.dispatchEvent(new CustomEvent("compact-storage", { detail: lastError }));
  const enqueue = (key, value, old) => {
    if (!known(key) || old === value) return;
    if (dictionary.has(key)) {
      try {
        const before = JSON.parse(old || "{}"), after = JSON.parse(value || "{}");
        const delta = pending[key] || {};
        for (const name of new Set([...Object.keys(before), ...Object.keys(after)])) {
          if (JSON.stringify(before[name]) !== JSON.stringify(after[name])) delta[name] = after[name] ?? null;
        }
        if (!Object.keys(delta).length) return;
        pending[key] = delta;
      } catch { pending[key] = value; }
    } else pending[key] = value;
    clearTimeout(timer);
    timer = setTimeout(() => flush(), 150);
  };
  const merge = (older, newer) => {
    const result = { ...older };
    for (const [key, value] of Object.entries(newer)) {
      result[key] = dictionary.has(key) && value && typeof value === "object" && result[key]
        ? { ...result[key], ...value } : value;
    }
    return result;
  };
  async function flush(leaving = false) {
    clearTimeout(timer);
    if (flight && leaving !== true) { const ok = await flight; return ok ? flush() : false; }
    // Unloading cannot wait for an older request. Its higher revision covers that request too, in case it dies.
    if (flight && leaving === true) pending = merge(sending, pending);
    if (!Object.keys(pending).length) return !lastError;
    const changes = pending;
    sending = changes;
    pending = {};
    const sent = ++seq;
    const request = (async () => {
      try {
        // The message is posted at once, so a save while the window closes still reaches the program.
        await window.duskHost.saveState({ changes, client, seq: sent });
        if (sent === seq) lastError = "";
      } catch (error) {
        // A pagehide save supersedes the older one; its late failure must not resurrect stale drafts or warnings.
        if (sent === seq) {
          pending = merge(changes, pending);
          lastError = "Changes have not been saved: " + error.message
            + ". Retrying automatically; keep this window open or export your draft.";
        }
      }
      if (sent === seq) report();
      return !lastError;
    })();
    flight = request;
    await request;
    if (flight === request) { flight = null; sending = null; }
    return !lastError;
  }
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (known(key) && !(key in saved)) {
        values[key] = nativeGet.call(localStorage, key);
        enqueue(key, values[key], null);
      }
    }
    for (const [key, value] of Object.entries(saved)) {
      try { nativeSet.call(localStorage, key, value); } catch { /* large attachments live with the program */ }
    }
  } catch { /* memory and the program also work when browser storage is disabled */ }
  Storage.prototype.getItem = function(key) {
    if (this === localStorage && known(String(key)) && key in values) return values[key];
    return nativeGet.call(this, key);
  };
  Storage.prototype.setItem = function(key, value) {
    key = String(key); value = String(value);
    if (this === localStorage && known(key)) {
      const old = values[key] ?? nativeGet.call(this, key);
      values[key] = value;
      enqueue(key, value, old);
      try { nativeSet.call(this, key, value); } catch { /* the program keeps the durable copy */ }
    } else nativeSet.call(this, key, value);
  };
  Storage.prototype.removeItem = function(key) {
    if (this === localStorage && known(key)) { enqueue(key, null, values[key]); delete values[key]; }
    nativeRemove.call(this, key);
  };
  addEventListener("storage", (event) => {
    if (known(event.key || "")) {
      if (event.newValue === null) delete values[event.key]; else values[event.key] = event.newValue;
    }
  });
  addEventListener("pagehide", () => { window.saveDrafts?.(); flush(true); });
  document.addEventListener("visibilitychange", () => { if (document.hidden) flush(); });
  addEventListener("online", () => flush());
  setInterval(() => { if (lastError) flush(); }, 5000);
  window.compactStorage = { flush, get error() { return lastError; } };
})();
