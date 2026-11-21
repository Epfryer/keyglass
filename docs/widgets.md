# KeyGlass widgets

A widget is a small, self-contained folder containing `widget.json` and the HTML file named by its `entry` field. KeyGlass renders the entry in an iframe with `sandbox="allow-scripts"`; it deliberately does not grant `allow-same-origin`. A widget has no direct access to the host DOM or Tauri APIs. Do not load external scripts, stylesheets, fonts, images, or network resources.

## Manifest

The manifest must have `schema: 1`, a unique lowercase `id` matching `[a-z0-9-]{3,40}`, a semantic `version`, descriptive `name`, `author`, and `description`, and a relative `.html` `entry` with no `..`, leading slash, or URL scheme. `size.w` is 120–600 and `size.h` is 60–400. The only permissions are `active-app`, `read-shortcuts`, `read-progress`, and `show-tip`. Unknown fields and permissions are rejected.

## Message API

Messages use `window.postMessage`. Every widget request is:

    { "kg": 1, "id": "request-1", "call": "activeApp" | "shortcuts" | "progress" | "showTip", "args": ... }

`args` is omitted except for `showTip`, where it is a plain-text string of at most 200 characters. The host replies to the iframe with either:

    { "kg": 1, "re": "request-1", "ok": true, "value": ... }
    { "kg": 1, "re": "request-1", "ok": false, "error": "..." }

The values are: `activeApp` → `{ key, name } | null`; `shortcuts` → `{ keys, title, plain }[]`; and `progress` → `{ today, gold, streakWeeks }`. `showTip` returns a successful response with an undefined value after the host displays the tip.

The host identifies a widget by the sending iframe window, never by a widget-supplied id. It ignores malformed messages and messages from other windows. Each widget may make at most 20 calls per second; extra calls receive `too many requests`.

## Permissions

A call requires both the matching declared permission and the user grant:

    activeApp  → active-app
    shortcuts  → read-shortcuts
    progress   → read-progress
    showTip    → show-tip

A missing declaration or grant returns `permission denied: <permission>`. A widget should treat denied calls as expected and keep its UI useful without them.

The host can push these events to permitted widgets:

    { "kg": 1, "event": "app-changed" }
    { "kg": 1, "event": "progress-changed" }

`app-changed` requires `active-app`; `progress-changed` requires `read-progress`. Refresh data when relevant events arrive. The bundled `today3` widget demonstrates the complete pattern.
