// The page's calls to the Compact program, given only to the top document the program
// serves. After the bridge fuad00 wrote for Compact in Dusk Code; requests, files and the
// saved state now all go this way, and the program passes them on to the core.
function installDuskWindow(key, platform, version) {
  if (top !== self || location.protocol !== "dusk:" || location.host !== "app" || location.pathname !== "/") return;

  // Each document has its own numbers, so an answer to the page before a reload is dropped.
  const documentId = crypto.randomUUID();
  const post = window.ipc.postMessage.bind(window.ipc);
  const pending = new Map();
  let sequence = 0, onCommand, onFrame;

  function call(command) {
    const id = ++sequence;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      try {
        const wire = JSON.stringify({ key, document: documentId, id, command });
        if (new Blob([wire]).size > 40 * 1024 * 1024) throw new Error("Window request is too large.");
        post(wire);
      }
      catch (error) { pending.delete(id); reject(error); }
    });
  }

  Object.defineProperty(window, "__duskDeliver", { value(message) {
    // A frame of the core, as it came: its status, or an event.
    if (message.Event !== undefined || message.Status !== undefined) { onFrame?.(message); return; }
    if (message.menu) {
      if (message.menu === "panel") window.compactPanels?.togglePanel();
      else onCommand?.(message.menu, message.value);
      return;
    }
    if (message.document !== documentId) return;
    const waiter = pending.get(message.id);
    if (!waiter) return;
    pending.delete(message.id);
    if (message.result?.Error !== undefined) waiter.reject(new Error(message.result.Error));
    else waiter.resolve(message.result);
  } });

  const host = (op, fields) => call({ host: { op, ...fields } });
  const types = { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", webp: "image/webp" };
  // The program cannot read the user's files; the app reads them and they are shown from memory.
  async function bytes(op, fields, type) {
    const text = atob(await host(op, fields));
    const data = new Uint8Array(text.length);
    for (let i = 0; i < text.length; i++) data[i] = text.charCodeAt(i);
    return URL.createObjectURL(new Blob([data], { type }));
  }

  Object.defineProperty(window, "duskHost", { value: Object.freeze({
    version,
    // The core's last status and the saved state, for a document that has just loaded.
    start: () => call("start"),
    ready: () => call("ready"),
    request: request => call({ request }),
    onFrame: listener => { onFrame = listener; },
    saveState: patch => call({ saveState: patch }),
    picture: path => bytes("picture", { path }, types[path.split(".").pop().toLowerCase()] || ""),
    pdf: path => bytes("pdf", { path }, "application/pdf"),
    card: (card, part = "image") => bytes("card", { card, part }, ""),
  }) });
  // Its presence tells the page that the terminal and the file actions are here.
  Object.defineProperty(window, "duskNative", { value: Object.freeze({
    fileAction: (path, action, editor = "code") => action === "reveal" ? host("reveal", { path })
      : action === "editor" ? host("edit", { path, editor })
      : Promise.reject(new Error("Unknown file action.")),
  }) });
  Object.defineProperty(window, "compactDesktop", { value: Object.freeze({
    platform,
    // The app saves the choice, this program exits and the native window opens.
    setInterface: choice => choice === "compact" ? Promise.resolve(choice) : host("use", { interface: "native" }),
    setShortcuts: keys => call({ setShortcuts: keys }),
    onCommand: listener => { onCommand = listener; },
    pickFolder: () => call("pickFolder"),
    attention: () => call("attention"),
    focus: () => call("focus"),
  }) });

  // What goes wrong in the page is written to the app's debug log, where a user can find it.
  const log = text => { try { post(JSON.stringify({ key, document: documentId, id: 0, command: { log: String(text).slice(0, 400) } })); } catch { /* the window is closing */ } };
  window.addEventListener("error", event => log(`${event.message} (${event.filename}:${event.lineno})`));
  window.addEventListener("unhandledrejection", event => log(`unhandled: ${event.reason?.message || event.reason}`));
  document.addEventListener("securitypolicyviolation", event => log(`blocked by the content policy: ${event.violatedDirective} ${event.blockedURI}`));

  // WKWebView can run navigation policy before its new-window callback. Hand a
  // clicked external link (including OAuth with noopener) directly to the OS.
  document.addEventListener("click", event => {
    const link = event.target.closest?.("a[href]");
    if (!link || event.defaultPrevented || !["http:", "https:"].includes(link.protocol)) return;
    event.preventDefault();
    host("open_link", { url: link.href }).catch(error => window.alert(error.message));
  });

  document.addEventListener("mousedown", event => {
    if (event.button === 0 && event.target instanceof Element &&
        event.target.closest(".drag, #head, #drawer > header") &&
        !event.target.closest("button, a, input, h1, [role=button]")) {
      void call("dragWindow");
    }
  });
}
