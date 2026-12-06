// Carry the page's requests and subscriptions to the core in Dusk's client protocol. The Compact program holds the
// pipe to the core and is the only way out of this page: there is no socket, no address and no sign-in here.
(() => {
  "use strict";
  const host = window.duskHost;
  if (!host) return;                         // not the window's own document
  const listeners = new Set();
  let status = null, saved, started = false;

  function emit(event) { for (const fn of listeners) fn(event); }
  // Every request goes the same way; what this interface may ask is decided by the core.
  const request = wire => host.request(wire);
  function script(src) {
    return new Promise((resolve, reject) => {
      const node = document.createElement("script");
      node.src = "/" + src + ".js"; node.onload = resolve;
      node.onerror = () => reject(new Error("Failed to load " + src + ". Reload this page to retry."));
      document.body.append(node);
    });
  }
  async function startInterface() {
    window.compactSavedState = saved;
    for (const src of ["state", "dusk-chat", "dusk-workbench", "dusk-files", "app", "suggestions", "i18n", "workbench", "terminal", "panels"]) {
      await script(src);
    }
    document.getElementById("app").inert = false;
    document.getElementById("input").focus();
    host.ready();
  }
  // The application loads once the core's status and the saved state are both here.
  function begin() {
    if (started || !status || !saved) return;
    started = true;
    startInterface().catch(error => { document.getElementById("app").inert = true; alert(error.message); });
  }
  host.onFrame(frame => {
    if (frame.Status) { status = frame.Status; begin(); }
    else emit(frame.Event);
  });
  window.dusk = {
    request, status: () => status,
    subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); },
    async route(path, body) {
      if (path === "/api/model-icons") return window.duskFiles.modelIcons(body.models);
      const wb = await window.duskWorkbench.route(path, body);
      if (wb !== undefined) return wb;
      const chat = await window.duskChat.route(path, body);
      if (chat !== undefined) return chat;
      throw new Error("This action is unavailable in Duskcode.");
    }
  };
  // A status that came before this document loaded is kept by the program.
  host.start().then(first => {
    saved = first.state || {};
    status ||= first.status?.Status || null;
    begin();
  }).catch(error => alert(error.message));
})();
