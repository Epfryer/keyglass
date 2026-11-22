# Model Scout Implementation Plan

> **For agentic workers:** use this plan task-by-task; tests first.

**Goal:** Recommend the best OpenRouter model/provider for a KeyGlass task based on measured quality, cost and time, reusing the existing frozen benchmark.

**Architecture:** Add a read-only CLI in the KeyGlass tools folder that reads the existing bench outputs and independent judge files, optionally enriches candidates with the public OpenRouter model/provider catalogue, computes quality-gated Pareto/ranked recommendations by task profile, and emits a readable report. Running paid benchmarks stays a separate explicit command with a visible spend cap; no API calls or settings rewrites during this first pass.

**Tech Stack:** Python 3 standard library; existing `keyglass-runner/bench/{testset.json,out/,judged-*.json}`.

**Spec:** Ethan asked to study OpenRouter for best deal by cost/time, inline with current KeyGlass content pipeline; use Luna.

## Global Constraints
- Reuse the fixed 34-item KeyGlass explanation testset and existing anonymous judge rows.
- Quality is a hard gate; speed or low price cannot compensate for incorrect explanations.
- Never run paid calls or write model settings automatically without explicit approval.
- Never display, persist, or log the OpenRouter API key.
- Keep the first deliverable read-only and report auditable inputs/weights.

## Review Focus
- Missing model answers must count as zero coverage/quality.
- Candidate has no judge rows or has zero/unknown latency/cost.
- Candidate is cheapest/fastest but fails minimum quality floor.
- Different tasks need different quality/cost/time priorities.
- Catalog API/network failure: local benchmark recommendation still works.

---

### Task 1: Pure recommendation engine

**Files:** create `tools/model_scout.py`, create `tools/test_model_scout.py`.

- [ ] Test first: metric aggregation, missing answers, quality gate, profiles, deterministic tie-break, Pareto dominance.
- [ ] Verify tests fail for missing module.
- [ ] Implement pure `aggregate(model, output, judge_rows, test_count) -> dict`, `recommend(metrics, profile) -> dict`, and `pareto(metrics) -> list`.
- [ ] Run tests.

### Task 2: Read-only CLI and report

**Files:** same `tools/model_scout.py`.

- [ ] CLI reads bench output and all available judge files; validates file shapes and joins rows by model.
- [ ] Support profiles `writer`, `fast`, `reviewer`, print why winner wins and all candidates' quality, wrong count, seconds, cost, coverage.
- [ ] Include optional OpenRouter public catalogue metadata (pricing + provider endpoint list) without sending inference requests.
- [ ] Run against actual bench records; do not invoke paid generation.

### Task 3: Verify and record

- [ ] Run Python tests, CLI report, inspect recommendation against existing bench report.
- [ ] Document initial learned rankings and caveat that prior runs differ in provider/model settings; do not claim controlled provider comparison.
- [ ] No commit or settings update without user's approval.
