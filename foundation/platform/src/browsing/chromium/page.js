// Runs in the page before its own scripts: tells the helper beside it what was copied.
(() => {
  const clipboard = navigator.clipboard;
  if (!clipboard) return;
  const write = clipboard.writeText.bind(clipboard);
  clipboard.writeText = (text) => {
    dispatchEvent(new CustomEvent("onyx-copied", { detail: String(text) }));
    return write(text).catch(() => undefined);
  };
})();
