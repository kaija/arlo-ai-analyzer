# Built-in model pricing — 2026-12-02

Refresh of `src/lib/openrouter-pricing.ts` (`make update-openrouter-pricing`:
452 → 456 models; 94 added, 90 removed) and a check of the hand-written tables
in `crates/usage-core/src/pricing.rs` / `src/pricing.ts` against it.

## Changes to the hand-written tables

| Model ID | Before | After | Why |
| --- | --- | --- | --- |
| claude-fable-5-2 (new) | fell through to generic Fable: 10 / 50 / 1.0 | 8 / 40 / 0.20 (writes 10 / 16) | New generation; family matching outranks the catalog, so it must be listed. OpenRouter `anthropic/claude-fable-5.2` and Anthropic's pricing agree. |
| claude-mythos-5-2 (new) | fell through to generic Fable: 10 / 50 / 1.0 | 8 / 40 / 0.20 (writes 10 / 16) | Listed under "Additional models" on [Anthropic's pricing page](https://platform.claude.com/docs/en/about-claude/pricing); cache hit 0.025x, same as Fable 5.2. Batch 4 / 20. Not on OpenRouter. |
| gemini-4-argon | 2 / 10 / 0.10 | 4 / 20 / 0.20 | Introductory rate ended 2026-11-30, as scheduled in the 2026-10-31 note. OpenRouter shows the same. |

Values are input / output / cache read, USD per million tokens.

## Checked, unchanged

All other Anthropic rows match OpenRouter (Opus 5.5, Sonnet 5.5, Haiku 5.5,
Fable 5.1, Opus 5, Sonnet 5, Fable 5, Opus/Sonnet/Haiku 4.x). GPT-6.1 Sol/Terra,
GPT-6 Sol/Luna/Astra, GPT-5.6 Luna/Terra, GPT-5.5 and the Gemini 3.x/2.5 rows
match too.

## Open items

- **gpt-5.6-sol**: the 4 / 20 / 0.40 promotional schedule was documented as
  "at least through 2026-11-21"; OpenRouter now lists 5 / 30 / 0.50 / 6.25.
  Web sources conflict on whether the post-promo rate is 5 / 30 or stays
  4 / 20. Left unchanged pending a check of OpenAI's model page.
- **gemini-3.8-flash**: OpenRouter lists 0.825 / 4.125; Google's official
  promotional rate is 0.75 / 3.75 through 2026-12-31, then 1.5 / 7.5 / 0.15 on
  2027-01-01. Refresh then.
- New OpenAI (gpt-6.2-sol / -astra) and Gemini 4 (neon / hydrogen / carbon)
  SKUs are priced from the catalog/snapshot only; add documented rows once
  they show up in transcripts and are verified against first-party pages.
