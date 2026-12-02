import { afterEach, describe, it, expect } from "vitest";
import { PRICING_TABLE, rateFor, contextWindow, estimatedCostUsd, estimateRequestCost, isModelPriced } from "./pricing";
import { FREE_PRICE, installCustomPrices } from "./lib/custom-pricing";
import type { Session } from "./types";

// A Codex session as the backend stores it: cost_usd is 0 because the Rust
// pricing table is Anthropic-only, so the rate has to come from the front end.
const codexSession: Session = {
  tool: "codex_cli",
  session_id: "01a017d3-fa04-7b32-9144-2f7c3d2245a7",
  project: "/Users/test/proj",
  started_at: "2026-08-19T02:22:43.408Z",
  model: "gpt-5.6-terra",
  input_tokens: 1_000_000,
  output_tokens: 1_000_000,
  cache_creation_tokens: 1_000_000,
  cache_write_5m: 1_000_000,
  cache_write_1h: 0,
  cache_read_tokens: 1_000_000,
  peak_context_tokens: 113_986,
  peak_context_model: "gpt-5.6-terra",
  compaction_count: 0,
  message_count: 45,
  cost_usd: 0,
};

describe("non-Anthropic pricing", () => {
  it("prices documented Codex models from the first-party table", () => {
    expect(rateFor("gpt-5.6-terra")).toEqual({
      inputPerMtok: 2,
      outputPerMtok: 12,
      cacheWrite5mPerMtok: 2.5,
      cacheWrite1hPerMtok: 2.5, // no 1h tier upstream — falls back, never 0
      cacheReadPerMtok: 0.2,
    });
  });

  it("prices every model observed in Codex records at its documented rate", () => {
    expect(rateFor("gpt-5.6-sol")).toMatchObject({
      inputPerMtok: 4,
      outputPerMtok: 20,
      cacheWrite5mPerMtok: 5,
      cacheWrite1hPerMtok: 5,
      cacheReadPerMtok: 0.4,
    });
    expect(rateFor("gpt-6-astra")).toMatchObject({
      inputPerMtok: 10,
      outputPerMtok: 50,
      cacheWrite5mPerMtok: 12.5,
      cacheWrite1hPerMtok: 12.5,
      cacheReadPerMtok: 1,
    });
    expect(rateFor("codex-auto-review")).toMatchObject({
      inputPerMtok: 2.5,
      outputPerMtok: 15,
      cacheReadPerMtok: 0.25,
    });
    expect(rateFor("gemma-4")).toEqual({
      inputPerMtok: 0,
      outputPerMtok: 0,
      cacheWrite5mPerMtok: 0,
      cacheWrite1hPerMtok: 0,
      cacheReadPerMtok: 0,
    });
    for (const model of ["gpt-5.5", "gpt-5.6-luna", "gpt-5.6-terra", "gpt-5.6-sol", "gpt-6-astra", "codex-auto-review", "gemma-4"]) {
      expect(isModelPriced(model)).toBe(true);
    }
  });

  it("estimates a Codex session's cost instead of reporting $0", () => {
    // 1M of each tier: input 2 + output 12 + cache write (1h fallback) 2.5 + read 0.2
    expect(estimatedCostUsd(codexSession)).toBeCloseTo(16.7, 10);
  });

  it("measures gpt context against Codex's window, not Claude's 200K", () => {
    expect(contextWindow("gpt-5.6-terra")).toBe(258_400);
    expect(contextWindow("claude-sonnet-4-5")).toBe(200_000);
  });
});

describe("newest Claude generations", () => {
  it("prices Opus 5.5 at $4/$20 with a $0.20 cache read", () => {
    for (const id of ["claude-opus-5-5", "claude-opus-5.5", "anthropic/claude-opus-5.5"]) {
      expect(rateFor(id)).toEqual({
        inputPerMtok: 4,
        outputPerMtok: 20,
        cacheWrite5mPerMtok: 5,
        cacheWrite1hPerMtok: 8,
        cacheReadPerMtok: 0.2,
      });
    }
  });

  it("prices Fable 5.1 cache reads at $0.25, not the 0.1x rule", () => {
    expect(rateFor("claude-fable-5-1")).toMatchObject({ inputPerMtok: 10, outputPerMtok: 50, cacheReadPerMtok: 0.25 });
    expect(rateFor("claude-fable-5")?.cacheReadPerMtok).toBe(1);
    expect(rateFor("claude-opus-5")?.cacheReadPerMtok).toBe(0.5);
  });

  it("prices Fable / Mythos 5.2 at $8/$40 with $0.20 cache reads, not the generic Fable rate", () => {
    for (const id of [
      "claude-fable-5-2",
      "claude-fable-5.2",
      "anthropic/claude-fable-5.2",
      "claude-mythos-5-2",
      "anthropic/claude-mythos-5.2",
    ]) {
      expect(rateFor(id), id).toEqual({
        inputPerMtok: 8,
        outputPerMtok: 40,
        cacheWrite5mPerMtok: 10,
        cacheWrite1hPerMtok: 16,
        cacheReadPerMtok: 0.2,
      });
    }
  });

  it("gives both a 1M context window", () => {
    expect(contextWindow("claude-opus-5-5")).toBe(1_000_000);
    expect(contextWindow("claude-fable-5-1")).toBe(1_000_000);
  });
});

describe("GPT-6 family", () => {
  it("prices GPT-6 Sol and Luna at OpenAI's documented rates", () => {
    expect(rateFor("gpt-6-sol")).toEqual({
      inputPerMtok: 2,
      outputPerMtok: 10,
      cacheWrite5mPerMtok: 2.5,
      cacheWrite1hPerMtok: 2.5,
      cacheReadPerMtok: 0.2,
    });
    expect(rateFor("gpt-6-luna")).toMatchObject({ inputPerMtok: 0.1, outputPerMtok: 0.5, cacheReadPerMtok: 0.01 });
  });

  it("keeps GPT-5.6 Sol on its own schedule", () => {
    expect(rateFor("gpt-5.6-sol")?.inputPerMtok).toBe(4);
  });
});

describe("October 2026 official pricing", () => {
  afterEach(() => installCustomPrices({}));

  it.each([
    ["gpt-6.1-sol", 2, 10, 0.1],
    ["openai/gpt-6.1-terra", 1, 5, 0.05],
    ["gpt-5.6-cyber", 12.5, 75, 1.25],
    ["gpt-6-rosalind", 15, 75, 1.5],
    ["claude-sonnet-5-5", 2, 10, 0.1],
    ["anthropic/claude-sonnet-5.5", 2, 10, 0.1],
    ["claude-5.5-sonnet-anthropic", 2, 10, 0.1],
    ["claude-sonnet-5", 2, 10, 0.2],
    ["claude-mythos-5-1", 10, 50, 0.25],
    ["gemini-4-argon", 4, 20, 0.2],
    ["google/gemini-3.8-flash", 0.75, 3.75, 0.075],
    ["google.gemini-3.6-flash", 0.75, 3.75, 0.075],
    ["gemini-3.5-flash-lite", 0.3, 2.5, 0.03],
  ])("prices %s from its official schedule", (model, input, output, cache) => {
    expect(rateFor(model as string)).toMatchObject({ inputPerMtok: input, outputPerMtok: output, cacheReadPerMtok: cache });
  });

  it("keeps every displayed built-in row consistent with actual lookup", () => {
    expect(new Set(PRICING_TABLE.map(e => e.model)).size).toBe(PRICING_TABLE.length);
    for (const { model, effectiveDate: _date, ...rate } of PRICING_TABLE) {
      expect(rateFor(model), model).toEqual(rate);
    }
  });

  it("applies Haiku's higher tier only above 100K, counting cached prompt tokens", () => {
    const id = "us.anthropic.claude-haiku-5-5";
    expect(estimateRequestCost(id, 100_000, 1_000, 0, 0, 0)).toBeCloseTo(0.0105, 10);
    expect(estimateRequestCost(id, 100_000, 1_000, 0, 0, 1)).toBeCloseTo(0.05250005, 10);
    expect(estimateRequestCost(id, 1, 1_000, 50_000, 50_000, 0)).toBeCloseTo(0.0837505, 10);
    expect(contextWindow("claude-haiku-5-5")).toBe(1_000_000);
  });

  it("applies Gemini Pro prompt tiers without treating session totals as one prompt", () => {
    expect(estimateRequestCost("google/gemini-3.1-pro-preview", 200_000, 1_000, 0, 0, 0)).toBeCloseTo(0.412, 10);
    expect(estimateRequestCost("google/gemini-3.1-pro-preview", 200_000, 1_000, 0, 0, 1)).toBeCloseTo(0.8180004, 10);
    expect(estimateRequestCost("gemini-2.5-pro", 200_001, 1_000, 0, 0, 0)).toBeCloseTo(0.5150025, 10);
    // 1M each: input 0.10 + output 0.50 + 5m write 0.125 (logged tier, not 1h) + read 0.01
    expect(estimatedCostUsd({ ...codexSession, model: "claude-haiku-5-5" })).toBeCloseTo(0.735, 10);
  });

  it("never overrides a custom rate with a provider's prompt tier", () => {
    installCustomPrices({ "claude-haiku-5-5": FREE_PRICE, "gemini-3.1-pro-preview": FREE_PRICE });
    expect(estimateRequestCost("claude-haiku-5-5", 300_000, 1_000, 0, 0, 0)).toBe(0);
    expect(estimateRequestCost("gemini-3.1-pro-preview", 300_000, 1_000, 0, 0, 0)).toBe(0);
  });
});
