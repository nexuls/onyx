// Runs beside each page in a world of its own, which the page cannot see or change. It
// tells what the browser without a window tells nobody: the pointer, lists, copying and its title
// as soon as that changes.
(() => {
  const tell = (what, value) => onyxTell(JSON.stringify([what, value]));
  let pressed = 0, pointer = "", list = null;
  const press = (event) => { if (event.isTrusted) pressed = Date.now(); };

  const overText = (event) => {
    const spot = document.caretRangeFromPoint(event.clientX, event.clientY);
    if (!spot || spot.startContainer.nodeType !== Node.TEXT_NODE) return false;
    const around = document.createRange();
    around.selectNodeContents(spot.startContainer);
    return [...around.getClientRects()].some((box) =>
      event.clientX >= box.left && event.clientX <= box.right &&
      event.clientY >= box.top && event.clientY <= box.bottom);
  };
  addEventListener("mousemove", (event) => {
    const target = event.composedPath()[0];
    if (!(target instanceof Element)) return;
    let now = getComputedStyle(target).cursor.split(",").pop().trim();
    if (now === "auto") {
      const editable = target.isContentEditable ||
        target.matches("textarea, input:not([type=button], [type=submit], [type=reset], [type=checkbox], [type=radio], [type=range], [type=color], [type=file], [type=image])");
      now = target.closest("a[href]") ? "pointer" : editable || overText(event) ? "text" : "default";
    }
    if (now !== pointer) tell("pointer", pointer = now);
  }, { capture: true, passive: true });

  addEventListener("mousedown", (event) => {
    press(event);
    const target = event.composedPath()[0];
    const found = target instanceof Element && target.closest("select");
    if (!found || event.button !== 0 || found.multiple || found.size > 1 || found.disabled) return;
    // The browser would open a window of its own for it, which nobody sees.
    event.preventDefault();
    found.focus();
    list = found;
    const box = found.getBoundingClientRect(), items = [];
    let group = null;
    for (const option of found.options) {
      const around = option.parentElement;
      if (around !== group && around instanceof HTMLOptGroupElement) items.push({ label: around.label, index: -1 });
      group = around;
      if (!option.hidden) items.push({ label: option.label, index: option.index, chosen: option.selected, off: option.disabled || around.disabled });
    }
    tell("list", { left: box.left - event.clientX, top: box.bottom - event.clientY, width: box.width, items });
  }, true);
  globalThis.onyxPick = (index) => {
    if (!list || index === list.selectedIndex) return;
    list.selectedIndex = index;
    list.dispatchEvent(new Event("input", { bubbles: true }));
    list.dispatchEvent(new Event("change", { bubbles: true }));
  };

  addEventListener("keydown", press, true);
  const chosen = () => {
    const at = document.activeElement;
    return at && typeof at.selectionStart === "number"
      ? at.value.slice(at.selectionStart, at.selectionEnd) : String(getSelection());
  };
  for (const kind of ["copy", "cut"]) {
    addEventListener(kind, (event) => {
      if (Date.now() - pressed > 5000) return;
      const text = event.defaultPrevented ? event.clipboardData.getData("text/plain") : chosen();
      if (text) tell("copied", text);
    });
  }
  // The page itself has written to the clipboard. That counts only after a press.
  addEventListener("onyx-copied", (event) => {
    if (Date.now() - pressed < 5000 && typeof event.detail === "string") tell("copied", event.detail);
  }, true);
  globalThis.onyxPaste = (text) => {
    const data = new DataTransfer();
    data.setData("text/plain", text);
    const event = new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true, composed: true });
    return (document.activeElement ?? document.body).dispatchEvent(event);
  };

  if (window === top) {
    let title = null;
    const look = () => { if (document.title !== title) tell("title", title = document.title); };
    const watch = () => {
      look();
      if (document.head) new MutationObserver(look).observe(document.head, { childList: true, subtree: true, characterData: true });
    };
    if (document.readyState === "loading") addEventListener("DOMContentLoaded", watch);
    else watch();
  }

  addEventListener("contextmenu", (event) => {
    if (event.defaultPrevented) return;
    const link = event.composedPath().find((it) => it instanceof Element && it.matches("a[href]"));
    tell("menu", link ? link.href : null);
  });
})();
