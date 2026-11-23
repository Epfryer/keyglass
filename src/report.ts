/**
 * The "Send my usage data" card, opened from the tray.
 *
 * It shows the exact JSON before anything leaves the machine: copy it, or save it to the
 * Desktop and attach it. No upload happens here — the upload endpoint does not exist yet,
 * and when it does this panel stays the preview in front of it.
 */
import { tabStops, wrapIndex } from "./focus";

export interface ReportDeps {
  /** Build the report — the same data the save/upload path uses. */
  preview(): Promise<unknown>;
  /** Write it beside the user and return the path. */
  save(): Promise<string>;
  copy(text: string): Promise<void>;
  log?(msg: string): void;
}

export interface ReportPanel {
  open(): Promise<void>;
  close(): void;
  isOpen(): boolean;
  /** The JSON currently shown, so tests can assert it is the payload and nothing else. */
  json(): string;
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> & { cls?: string } = {},
  ...kids: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  const { cls, ...rest } = props;
  if (cls) e.className = cls;
  Object.assign(e, rest);
  e.append(...kids);
  return e;
}

export function setupReportPanel(deps: ReportDeps): ReportPanel {
  const log = (m: string) => deps.log?.(m);

  const title = el("h2", { id: "kg-report-title" }, "Send my usage data");
  const intro = el(
    "p",
    { id: "kg-report-intro", cls: "kg-intro" },
    "This is exactly what KeyGlass would send. Nothing has been sent yet.",
  );
  const x = el("button", { type: "button", cls: "kg-x", title: "Close" }, "×");
  x.setAttribute("aria-label", "Close the usage data preview");

  const pre = el("pre", { cls: "kg-report-json" });
  const hint = el(
    "p",
    { cls: "kg-hint" },
    "Shortcut names and counts for the apps you used. Never your keystrokes, window titles, file names or folder paths.",
  );
  const status = el("p", { cls: "kg-hint kg-status" });
  status.setAttribute("role", "status");
  status.setAttribute("aria-live", "polite");

  const copy = el("button", { type: "button", cls: "kg-btn" }, "Copy");
  copy.dataset.act = "copy";
  const save = el("button", { type: "button", cls: "kg-btn kg-done" }, "Save to Desktop");
  save.dataset.act = "save";
  const done = el("button", { type: "button", cls: "kg-btn" }, "Done");
  done.dataset.act = "done";
  const actions = el("div", { cls: "kg-actions" }, copy, save, done);

  const dialog = el(
    "div",
    { cls: "kg-card", tabIndex: -1 },
    el("div", { cls: "kg-head" }, title, x),
    intro,
    pre,
    hint,
    status,
    actions,
  );
  dialog.setAttribute("role", "dialog");
  dialog.setAttribute("aria-modal", "true");
  dialog.setAttribute("aria-labelledby", title.id);
  dialog.setAttribute("aria-describedby", intro.id);

  const root = el("div", { id: "kg-report", hidden: true }, dialog);
  document.body.append(root);

  let text = "";
  const isOpen = () => !root.hidden;

  async function open(): Promise<void> {
    status.textContent = "Reading what would be sent…";
    try {
      // Indented so a person can actually read it before sending.
      text = JSON.stringify(await deps.preview(), null, 2);
      pre.textContent = text;
      status.textContent = "";
    } catch (err) {
      text = "";
      pre.textContent = "";
      status.textContent = "Couldn't build the report.";
      log(`report preview failed: ${String(err)}`);
    }
    root.hidden = false;
    dialog.focus();
    log("report panel open");
  }

  function close(): void {
    if (!isOpen()) return;
    root.hidden = true;
    log("report panel closed");
  }

  copy.addEventListener("click", () => {
    if (!text) return;
    void deps
      .copy(text)
      .then(() => {
        status.textContent = "Copied to the clipboard.";
        log("report copied");
      })
      .catch((err) => {
        status.textContent = "Couldn't copy. Use Save to Desktop instead.";
        log(`report copy failed: ${String(err)}`);
      });
  });

  save.addEventListener("click", () => {
    status.textContent = "Saving…";
    void deps
      .save()
      .then((path) => {
        status.textContent = `Saved to ${path}`;
        log("report saved");
      })
      .catch((err) => {
        status.textContent = "Couldn't save the report.";
        log(`report save failed: ${String(err)}`);
      });
  });

  done.addEventListener("click", () => close());
  x.addEventListener("click", () => close());
  // A click on the dimmed area closes the card, never the guide beneath it.
  root.addEventListener("mousedown", (e) => {
    if (e.target === root) {
      e.preventDefault();
      close();
    }
  });

  // Keys inside the card stay inside the card.
  dialog.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "Tab") {
      e.stopPropagation();
      const stops = tabStops(dialog);
      const i = stops.indexOf(document.activeElement as HTMLElement);
      const j = i < 0 ? (e.shiftKey ? stops.length - 1 : 0) : wrapIndex(stops.length, i, e.shiftKey);
      if (j !== null && stops[j]) {
        e.preventDefault();
        stops[j].focus();
      }
    }
  });

  return { open, close, isOpen, json: () => text };
}
