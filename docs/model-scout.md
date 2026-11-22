# KeyGlass model scout

The scout compares OpenRouter models using our existing frozen `keyglass-runner/bench/testset.json` (34 official-doc-backed AutoCAD items), generated answers in `bench/out/`, and blind independent judge files `bench/judged-*.json`.

## Run it

```bash
python tools/model_scout.py --profile writer
python tools/model_scout.py --profile fast
python tools/model_scout.py --profile reviewer
python tools/model_scout.py --profile writer --catalog  # free public OpenRouter model/provider GETs
python -m unittest tools.test_model_scout -v
```

It does not run inference or change settings. Paid model generation and judging must be an explicit separate decision. Use `bench.py gen` and `bench.py judge` only after setting a spend ceiling and confirming it.

## Decision method

Every candidate must have at least 95% test coverage and clear the task quality floor (writer 90%, fast 88%, reviewer 93%). Quality is measured from blind scores: 65% factual accuracy, 25% beginner helpfulness and 10% style; missing answers or judge records count as zero. This is deliberately a gate first: a cheap, fast model that misses facts cannot win.

Above the gate, the scout uses a transparent weighted score. Writer: quality .50, cost .35, time .15. Fast: .50/.15/.35. Reviewer: .80/.10/.10. Cost is generation cost per 1,000 completed explanations; time is measured seconds per completed test item. Pareto report keeps models not dominated on quality, cost and time. Tie breaks are deterministic.

`--catalog` retrieves the public OpenRouter provider endpoint list and pricing for each candidate. It only reports public list prices; it does not probe provider latency or spend money. A cheapest listed provider is not yet a recommendation until tested with the same prompts, output schema, temperature, retries, region and concurrency.

## First read-only result (2026-11-22)

- Recommended writer on this benchmark: **openai/gpt-5.6-luna** — 94.1% composite quality, 1 judged accuracy error across 34 items, 0.31 seconds/item, $0.24 per 1,000 generated explanations.
- **anthropic/claude-haiku-5.5** scores slightly higher (94.7%, also 1 accuracy error), but takes 0.54 seconds/item and costs $0.30/1,000. Under the current writer weighting, Luna is the better quality-gated price/time trade.
- DeepSeek v4.1 Flash: 83.8%, 12 judged accuracy errors, 0.46 sec/item, $0.26/1,000. It is inexpensive, but fails the writer quality gate; do not promote it for unreviewed content based on this dataset alone.
- The public catalog currently lists multiple DeepSeek providers; one observed low output price is Baidu at about $0.199/M output tokens. Provider latency stats were blank for this model. Existing DeepSeek run used different provider settings from the proposed Nebius route, so this is not a controlled provider comparison.
- Existing blind judges were OpenAI GPT-5.6 Terra and Anthropic Claude Sonnet 5.5. Their combined judging cost was about $1.06, separate from candidate generation costs; future comparisons should amortize and show judge cost explicitly.

These are results from existing historical runs, not a fresh paid A/B. The scout does not auto-change `doc_author.py`; next optimization is a small controlled writer/provider comparison, with Ethan's approval of its spend cap, on the same 34-item set. Rejudge candidates blind with an independent non-writer model, record run/provider/settings and actual `usage.cost`/elapsed time, and keep failed or unreviewed items out of production packs.
