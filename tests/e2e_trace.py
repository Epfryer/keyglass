"""Diagnostic wrapper: retain E2E assertions; record injection timing in Sandbox only."""
import json
import os
import time
from pathlib import Path
import e2e

original_draw = e2e.draw
original_move = e2e.move_to
traces = []
active = None


def traced_move(x, y):
    original_move(x, y)
    if active is not None:
        active.append([round(x), round(y), round(time.monotonic() * 1000)])


def traced_draw(points, ms_per_px=0.8):
    global active
    active = []
    start = time.monotonic()
    print(f"[TRACE] draw start vertices={len(points)} fg={e2e.fg()} overlays={e2e.visible_overlays()}", flush=True)
    try:
        return original_draw(points, ms_per_px)
    finally:
        trace = {"vertices": len(points), "elapsed_ms": round((time.monotonic() - start) * 1000), "points": active}
        traces.append(trace)
        active = None
        print(f"[TRACE] draw end elapsed_ms={trace['elapsed_ms']} fg={e2e.fg()} overlays={e2e.visible_overlays()}", flush=True)
        out = Path(os.environ["KG_OUT"])
        (out / "gesture-injection-timings.json").write_text(json.dumps(traces), encoding="utf-8")


e2e.move_to = traced_move
e2e.draw = traced_draw
if __name__ == "__main__":
    e2e.main()
