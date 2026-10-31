# Built-in model pricing — 2026-10-31

Verified on 2026-10-31 (Asia/Taipei). Scope: text/code models used by the
analyzer, Standard API pricing in USD per million tokens. Existing legacy
models remain for log estimation; this is not a list of guaranteed account
access. Specialized audio, image/video generation and embedding SKUs require
different usage units and are outside this token-only table.

## Official sources

- [Claude models and IDs](https://platform.claude.com/docs/en/models/overview)
  and [pricing](https://platform.claude.com/docs/en/about-claude/pricing).
- [OpenAI catalog](https://developers.openai.com/api/docs/models/all),
  [pricing](https://developers.openai.com/api/docs/pricing),
  [GPT-6.1 Sol](https://developers.openai.com/api/docs/models/gpt-6.1-sol),
  [GPT-6.1 Terra](https://developers.openai.com/api/docs/models/gpt-6.1-terra).
- [Google Gemini Developer API pricing](https://ai.google.dev/gemini-api/docs/pricing).

## Current flagship rates

| Model ID | Input | Output | Cache read | Cache write (short / long retention) |
| --- | ---: | ---: | ---: | ---: |
| claude-fable-5-1 | 10 | 50 | 0.25 | 12.5 / 20 |
| claude-opus-5-5 | 4 | 20 | 0.20 | 5 / 8 |
| claude-sonnet-5-5 | 2 | 10 | 0.10 | 2.5 / 4 |
| claude-haiku-5-5, prompt ≤100K | 0.10 | 0.50 | 0.01 | 0.125 / 0.20 |
| claude-haiku-5-5, prompt >100K | 0.50 | 2.50 | 0.05 | 0.625 / 1 |
| gpt-6-astra | 10 | 50 | 1 | 12.5 / 25 |
| gpt-6.1-sol | 2 | 10 | 0.10 | 2.5 / 5 |
| gpt-6.1-terra | 1 | 5 | 0.05 | 1.25 / 2.5 |
| gpt-6-luna | 0.10 | 0.50 | 0.01 | 0.125 / 0.25 |
| gemini-4-argon | 2 | 10 | 0.10 | — |
| gemini-3.8-flash | 0.75 | 3.75 | 0.075 | — |
| gemini-3.5-flash-lite | 0.30 | 2.50 | 0.03 | — |

Claude uses 5m / 1h retention; OpenAI uses 30m / 12h. The app's transcript
schema only distinguishes Anthropic TTLs, so OpenAI estimates retain the
30m rate in both existing write fields. The 12h rates above are reference
information, not an implemented retention-tier estimate.

## Other additions and corrections

Sonnet 5's $2/$10 introductory price is now its standard price, replacing the
incorrect $3/$15 entry. Mythos 5.1 cache reads are $0.25; Mythos 5 remains $1.
Both Mythos IDs and the missing Sonnet 4 row are now in the built-in list.

Additional OpenAI text SKUs (input / output / cache read / 30m write):
GPT-5.6 Cyber 12.5 / 75 / 1.25 / 15.625; GPT-6 Rosalind 15 / 75 / 1.5 / 18.75;
GPT-Rosalind Research and Discovery 5 / 25 / 0.5 / no separate write rate.
Restricted-access models are included for recognizing logs, not as an access claim.

Google also includes 3.6 Flash (same current rates as 3.8 Flash), 3.1 Flash-Lite
(0.25 / 1.5 / 0.025), 3.1 Pro Preview and its customtools variant (2 / 12 / 0.2),
3 Flash Preview (0.5 / 3 / 0.05), 2.5 Pro (1.25 / 10 / 0.125), 2.5 Flash
(0.3 / 2.5 / 0.03), and 2.5 Flash-Lite (0.1 / 0.4 / 0.01). These are paid-tier
text rates, even where Google also offers a free tier.

## Estimation boundaries and next price changes

- Haiku 5.5 requests count uncached input plus cache writes and reads toward
  the 100K boundary. [Official tier prices](https://platform.claude.com/docs/en/models/haiku-5-5/overview).
- Above 200K prompt tokens, Gemini 3.1 Pro uses 4 / 18 / 0.4 and 2.5 Pro uses
  2.5 / 15 / 0.25. These tiers apply to individual request estimates. Session
  aggregates without per-request lengths use base rates; summing an entire
  session must not trigger a request-length surcharge.
- Argon changes to 4 / 20 / 0.2 on **2026-12-01**. Gemini 3.8 and 3.6 Flash
  change to 1.5 / 7.5 / 0.15 on **2027-01-01**. Refresh this snapshot then;
  rates do not switch automatically or reconstruct historical invoices.
- Google cache storage depends on token-hours, not token writes; it is excluded.
  Argon only supports implicit caching. Tool charges and modality-specific
  rates are excluded, as are Batch/Flex/Fast discounts or premiums.
- OpenAI API long-context surcharges (>272K prompt tokens for GPT-6.1:
  2× input/cache, 1.5× output) remain outside the existing estimator.
  Subscription billing is not equivalent to these API estimates.
- User-entered rates retain priority. Official rates cover bare IDs and known
  OpenAI/Google namespaces before downloaded or bundled OpenRouter fallbacks.
  The existing bare `gemma-4` free interpretation is not extended to paid hosts.
