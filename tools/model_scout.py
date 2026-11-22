"""Read-only OpenRouter scout for KeyGlass explanation jobs.

Uses the existing frozen KeyGlass benchmark and independent blind judge scores.
No model calls are made; use bench.py gen/judge explicitly to update evidence.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
BENCH = Path(r"C:\Users\epf20\dev\keyglass-runner\bench")
FLOORS = {"writer": 0.90, "fast": 0.88, "reviewer": 0.93}
WEIGHTS = {
    # Quality is always present; profiles shift only cost vs. time after the quality gate.
    "writer": {"quality": 0.50, "cost": 0.35, "time": 0.15},
    "fast": {"quality": 0.50, "cost": 0.15, "time": 0.35},
    "reviewer": {"quality": 0.80, "cost": 0.10, "time": 0.10},
}


def aggregate(model: str, output: dict[str, Any], judge_rows: list[dict[str, Any]], test_count: int) -> dict[str, Any]:
    """Combine measured generation data and judge scores; missing answers score zero."""
    items = output.get("items") or {}
    answered = len(items)
    coverage = answered / test_count if test_count else 0.0
    rows = [r for r in judge_rows if r.get("model") == model]
    by_item: dict[str, list[dict[str, Any]]] = {}
    for row in rows:
        by_item.setdefault(str(row.get("id", "")), []).append(row)
    # Average judge scores per item first; unjudged/missing items count as zero.
    scores = []
    wrong = 0
    for item_id in items:
        judgments = by_item.get(item_id, [])
        if not judgments:
            scores.append(0.0)
            continue
        scores.append(sum(
            0.65 * max(0, min(3, float(r.get("accuracy", 0)))) / 3
            + 0.25 * max(0, min(2, float(r.get("helpful", 0)))) / 2
            + 0.10 * max(0, min(1, float(r.get("style", 0))))
            for r in judgments
        ) / len(judgments))
        if any(float(r.get("accuracy", 0)) <= 1 for r in judgments):
            wrong += 1
    # Unanswered test items are explicit zero-quality items.
    quality = sum(scores) / test_count if test_count else 0.0
    cost = max(0.0, float(output.get("cost") or 0.0))
    secs = max(0.0, float(output.get("secs") or 0.0))
    return {
        "model": model, "quality": quality, "coverage": coverage,
        "answered": answered, "test_count": test_count, "judged": len(rows),
        "wrong": wrong, "seconds": secs, "seconds_per_item": secs / answered if answered else 0.0,
        "cost": cost, "cost_per_1000": cost / answered * 1000 if answered else 0.0,
    }


def pareto(metrics: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Keep candidates not dominated on quality, cost and speed (missing data is worst)."""
    frontier = []
    for a in metrics:
        if any(
            b is not a
            and b["quality"] >= a["quality"]
            and b["cost_per_1000"] <= a["cost_per_1000"]
            and b["seconds_per_item"] <= a["seconds_per_item"]
            and (b["quality"] > a["quality"] or b["cost_per_1000"] < a["cost_per_1000"] or b["seconds_per_item"] < a["seconds_per_item"])
            for b in metrics
        ):
            continue
        frontier.append(a)
    return sorted(frontier, key=lambda m: m["model"])


def recommend(metrics: list[dict[str, Any]], profile: str) -> dict[str, Any] | None:
    """Choose a reproducible winner after a hard quality/coverage gate."""
    if profile not in WEIGHTS:
        raise ValueError(f"unknown profile: {profile}")
    floor = FLOORS[profile]
    eligible = [m for m in metrics if m["quality"] >= floor and m["coverage"] >= 0.95]
    if not eligible:
        return None
    max_cost = max((m["cost_per_1000"] for m in eligible), default=0.0) or 1.0
    max_time = max((m["seconds_per_item"] for m in eligible), default=0.0) or 1.0
    w = WEIGHTS[profile]
    def score(m: dict[str, Any]) -> float:
        cost_eff = 1 - m["cost_per_1000"] / max_cost
        time_eff = 1 - m["seconds_per_item"] / max_time
        return w["quality"] * m["quality"] + w["cost"] * cost_eff + w["time"] * time_eff
    return sorted(eligible, key=lambda m: (-score(m), -m["quality"], m["cost_per_1000"], m["seconds_per_item"], m["model"]))[0]


def load_bench(bench: Path = BENCH) -> list[dict[str, Any]]:
    """Join existing model outputs to all available independent judge rows."""
    testset = json.loads((bench / "testset.json").read_text(encoding="utf-8"))
    rows: list[dict[str, Any]] = []
    for path in sorted(bench.glob("judged-*.json")):
        try:
            rows.extend(json.loads(path.read_text(encoding="utf-8")).get("rows", []))
        except (OSError, json.JSONDecodeError) as exc:
            print(f"skip {path.name}: {exc}", file=sys.stderr)
    results = []
    for path in sorted((bench / "out").glob("*.json")):
        try:
            out = json.loads(path.read_text(encoding="utf-8"))
            results.append(aggregate(out["model"], out, rows, len(testset)))
        except (OSError, json.JSONDecodeError, KeyError, TypeError, ValueError) as exc:
            print(f"skip {path.name}: {exc}", file=sys.stderr)
    return results


def fetch_catalog(model: str, timeout: float = 10.0) -> dict[str, Any]:
    """Read OpenRouter's public model/provider prices; this is a free GET, not an inference call."""
    url = f"https://openrouter.ai/api/v1/models/{model}/endpoints"
    request = urllib.request.Request(url, headers={"Accept": "application/json", "User-Agent": "KeyGlass-Model-Scout/1.0"})
    with urllib.request.urlopen(request, timeout=timeout) as response:
        data = json.load(response).get("data", {})
    endpoints = []
    for ep in data.get("endpoints", []):
        p = ep.get("pricing", {})
        try:
            inp = float(p["prompt"])
            out = float(p["completion"])
        except (KeyError, TypeError, ValueError):
            continue
        endpoints.append({"provider": ep.get("provider_name", "unknown"), "tag": ep.get("tag", ""),
                          "input_per_million": inp * 1_000_000, "output_per_million": out * 1_000_000,
                          "uptime_30m": ep.get("uptime_last_30m"), "latency_30m": ep.get("latency_last_30m"),
                          "throughput_30m": ep.get("throughput_last_30m")})
    return {"model": model, "endpoints": sorted(endpoints, key=lambda e: (e["output_per_million"], e["input_per_million"]))}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=sorted(WEIGHTS), default="writer")
    parser.add_argument("--bench", type=Path, default=BENCH)
    parser.add_argument("--catalog", action="store_true", help="also fetch public prices for models with benchmark results")
    args = parser.parse_args()
    metrics = load_bench(args.bench)
    if not metrics:
        print(f"No benchmark outputs under {args.bench / 'out'}", file=sys.stderr)
        return 2
    if args.catalog:
        for m in metrics:
            try:
                catalog = fetch_catalog(m["model"])
                m["providers"] = catalog["endpoints"]
                if catalog["endpoints"]:
                    p = catalog["endpoints"][0]
                    print(f"catalog {m['model']}: cheapest output {p['provider']} ({p['tag']}) ${p['output_per_million']:.4g}/M")
            except (OSError, ValueError, json.JSONDecodeError) as exc:
                print(f"catalog unavailable for {m['model']}: {exc}", file=sys.stderr)
    winner = recommend(metrics, args.profile)
    print(f"profile={args.profile} quality_floor={FLOORS[args.profile]:.0%} (quality weight .65 accuracy/.25 helpful/.10 style; missing scores=0)")
    print(f"{'model':42} quality coverage wrong sec/item $/1000cmds judged")
    for m in sorted(metrics, key=lambda x: (-x["quality"], x["cost_per_1000"], x["seconds_per_item"], x["model"])):
        mark = " <- recommended" if winner and m["model"] == winner["model"] else "" if m["quality"] >= FLOORS[args.profile] and m["coverage"] >= .95 else " [below gate]"
        print(f"{m['model']:42} {m['quality']:7.1%} {m['coverage']:6.1%} {m['wrong']:5} {m['seconds_per_item']:8.2f} ${m['cost_per_1000']:10.2f} {m['judged']:5}{mark}")
    if winner is None:
        print("No model meets both the minimum quality and coverage gate; do not use auto-selection.")
        return 1
    print("Pareto frontier:", ", ".join(m["model"] for m in pareto(metrics)))
    print("Evidence: existing runs and judges may use different providers/settings; provider comparison is not controlled yet.")
    print("No inference calls made; no settings changed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
