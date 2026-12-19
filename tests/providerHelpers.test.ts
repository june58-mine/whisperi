import { describe, expect, test } from "bun:test";
import {
  getApiKey,
  getApiKeyField,
  getReasoningProviders,
  getTranscriptionProviders,
  providerDisplayName,
} from "../src/components/settings/providerHelpers";
import type { Settings } from "../src/hooks/useSettings";
import modelRegistry from "../src/models/modelRegistryData.json";

const settings = {
  openaiApiKey: "openai-test-key",
  deepseekApiKey: "deepseek-test-key",
  cohereApiKey: "cohere-test-key",
} as Settings;

describe("DeepSeek enhancement provider", () => {
  test("uses a separate API key and reports whether it is configured", () => {
    expect(getApiKeyField("deepseek")).toBe("deepseekApiKey");
    expect(getApiKey(settings, "deepseek")).toBe("deepseek-test-key");
    expect(getApiKey(settings, "openai")).toBe("openai-test-key");
    expect(providerDisplayName("deepseek")).toBe("DeepSeek");
    expect(getReasoningProviders(settings).find((p) => p.id === "deepseek"))
      .toMatchObject({ name: "DeepSeek", hasKey: true });
    expect(getReasoningProviders({ ...settings, deepseekApiKey: "" })
      .find((p) => p.id === "deepseek")?.hasKey).toBe(false);
  });

  test("offers refinement models without exposing an audio transcription provider", () => {
    const provider = modelRegistry.cloudProviders.find((p) => p.id === "deepseek");
    expect(provider?.models.map((m) => m.id)).toEqual([
      "deepseek-flash",
      "deepseek-v4-pro",
    ]);
    expect(getTranscriptionProviders(settings).some((p) => p.id === "deepseek")).toBe(false);
    expect(modelRegistry.transcriptionProviders.some((p) => p.id === "deepseek")).toBe(false);
  });
});

describe("Cohere transcription provider", () => {
  test("uses a separate API key and reports whether it is configured", () => {
    expect(getApiKeyField("cohere")).toBe("cohereApiKey");
    expect(getApiKey(settings, "cohere")).toBe("cohere-test-key");
    expect(providerDisplayName("cohere")).toBe("Cohere");
    expect(getTranscriptionProviders(settings).find((p) => p.id === "cohere"))
      .toMatchObject({ name: "Cohere", hasKey: true });
    expect(getTranscriptionProviders({ ...settings, cohereApiKey: "" })
      .find((p) => p.id === "cohere")?.hasKey).toBe(false);
  });

  test("offers Transcribe 2.0 batch models without exposing a reasoning provider", () => {
    const provider = modelRegistry.transcriptionProviders.find((p) => p.id === "cohere");
    expect(provider?.models.map((m) => m.id)).toEqual([
      "cohere-transcribe-2.0",
      "cohere-transcribe-2.0-nano",
    ]);
    expect(provider?.models.every((m) => m.streaming === false)).toBe(true);
    expect(getReasoningProviders(settings).some((p) => p.id === "cohere")).toBe(false);
    expect(modelRegistry.cloudProviders.some((p) => p.id === "cohere")).toBe(false);
  });
});
