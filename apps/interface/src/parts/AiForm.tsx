// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / AiForm
//  Choosing a language model, the same way in setup and in Settings.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import type { Setup } from "../api";
import type { Ai, AiSettings, KeyChange } from "../api/types";

export interface Preset {
  id: string;
  name: string;
  /** One line under the name. */
  about: string;
  service: AiSettings["service"];
  address: string;
  /** Runs on this PC, so nothing leaves it and no key is needed. */
  local: boolean;
  key: "none" | "needed" | "optional";
  note?: string;
}

// Only addresses. Model names change too often to be written down here, so
// the person types the one their provider lists.
export const PRESETS: Preset[] = [
  {
    id: "ollama",
    name: "Ollama",
    about: "Free, runs on this PC",
    service: "ollama",
    address: "http://127.0.0.1:11434",
    local: true,
    key: "none",
    note: "Install Ollama, then download a model with: ollama pull NAME",
  },
  {
    id: "lmstudio",
    name: "LM Studio",
    about: "Free, runs on this PC",
    service: "open_ai_compatible",
    address: "http://127.0.0.1:1234/v1",
    local: true,
    key: "none",
    note: "Load a model in LM Studio and start its local server first.",
  },
  {
    id: "openai",
    name: "OpenAI",
    about: "Your own API key",
    service: "open_ai_compatible",
    address: "https://api.openai.com/v1",
    local: false,
    key: "needed",
  },
  {
    id: "anthropic",
    name: "Anthropic Claude",
    about: "Your own API key",
    service: "open_ai_compatible",
    address: "https://api.anthropic.com/v1",
    local: false,
    key: "needed",
    note: "Uses Anthropic's OpenAI-compatible endpoint, which Anthropic describes as meant for testing and comparison.",
  },
  {
    id: "mistral",
    name: "Mistral",
    about: "Your own API key",
    service: "open_ai_compatible",
    address: "https://api.mistral.ai/v1",
    local: false,
    key: "needed",
  },
  {
    id: "openrouter",
    name: "OpenRouter",
    about: "Many models, one key",
    service: "open_ai_compatible",
    address: "https://openrouter.ai/api/v1",
    local: false,
    key: "needed",
  },
  {
    id: "groq",
    name: "Groq",
    about: "Your own API key",
    service: "open_ai_compatible",
    address: "https://api.groq.com/openai/v1",
    local: false,
    key: "needed",
  },
  {
    id: "custom",
    name: "Company gateway",
    about: "Any address that speaks /chat/completions",
    service: "open_ai_compatible",
    address: "",
    local: false,
    key: "optional",
    note: "Your gateway must accept the key as a Bearer token. Ask whoever runs it for the address and model name.",
  },
];

export interface AiDraft {
  on: boolean;
  preset: string;
  settings: AiSettings;
  /** A key typed now. Empty keeps the saved one. */
  key: string;
  hasKey: boolean;
}

export function draftFrom(ai: Ai): AiDraft {
  const preset = PRESETS.find((p) => p.address && p.address === ai.settings.address.replace(/\/$/, ""));
  return {
    on: ai.on,
    preset: preset?.id ?? (ai.on ? "custom" : "ollama"),
    settings: ai.settings,
    key: "",
    hasKey: ai.has_key,
  };
}

export const presetOf = (draft: AiDraft) => PRESETS.find((p) => p.id === draft.preset) ?? PRESETS[0]!;

const isLocal = (address: string) => /^https?:\/\/(127\.0\.0\.1|localhost|\[::1\])(:|\/|$)/.test(address.trim());

export function keyChange(draft: AiDraft): KeyChange {
  if (presetOf(draft).key === "none") return { do: "forget" };
  if (draft.key.trim()) return { do: "set", key: draft.key.trim() };
  return { do: "keep" };
}

/** What is still missing, in words. Empty when the draft can be saved. */
export function missing(draft: AiDraft): string[] {
  if (!draft.on) return [];
  const preset = presetOf(draft);
  const out: string[] = [];
  if (!draft.settings.address.trim()) out.push("the address");
  if (!draft.settings.model.trim()) out.push("the model name");
  if (preset.key === "needed" && !draft.key.trim() && !draft.hasKey) out.push("the API key");
  if (!isLocal(draft.settings.address) && !draft.settings.allow_remote)
    out.push("your permission to send evidence out");
  return out;
}

/** A one line description for a review list. */
export function describe(draft: AiDraft): string {
  if (!draft.on) return "Off";
  const preset = presetOf(draft);
  const where = isLocal(draft.settings.address) ? "on this PC" : `at ${hostOf(draft.settings.address)}`;
  return `${preset.name}, ${draft.settings.model || "no model yet"}, ${where}`;
}

export function hostOf(address: string): string {
  try {
    return new URL(address).host;
  } catch {
    return address;
  }
}

export function AiForm({ draft, change, setup }: { draft: AiDraft; change: (draft: AiDraft) => void; setup: Setup }) {
  const [test, setTest] = useState<{ state: "working" | "good" | "bad"; text: string }>();
  const preset = presetOf(draft);
  const local = isLocal(draft.settings.address);

  const set = (part: Partial<AiDraft>) => {
    change({ ...draft, ...part });
    setTest(undefined);
  };
  const setSettings = (part: Partial<AiSettings>) => set({ settings: { ...draft.settings, ...part } });
  const choose = (next: (typeof PRESETS)[number]) =>
    set({
      on: true,
      preset: next.id,
      settings: {
        service: next.service,
        address: next.address,
        model: next.id === draft.preset ? draft.settings.model : "",
        allow_remote: next.local ? false : draft.settings.allow_remote,
      },
    });

  const runTest = () => {
    setTest({ state: "working", text: "Asking the model one short question…" });
    setup.testAi(draft.settings, keyChange(draft)).then(
      (text) => setTest({ state: "good", text }),
      (error: Error) => setTest({ state: "bad", text: error.message }),
    );
  };
  const gaps = missing(draft);

  return (
    <div className="ai-form">
      <fieldset className="options">
        <legend>Provider</legend>
        <label className={draft.on ? "option" : "option picked"}>
          <input type="radio" name="provider" checked={!draft.on} onChange={() => set({ on: false })} />
          <strong>Off</strong>
          <span>Bazus works fully without it</span>
        </label>
        {PRESETS.map((p) => (
          <label key={p.id} className={draft.on && draft.preset === p.id ? "option picked" : "option"}>
            <input
              type="radio"
              name="provider"
              checked={draft.on && draft.preset === p.id}
              onChange={() => choose(p)}
            />
            <strong>{p.name}</strong>
            <span>{p.about}</span>
          </label>
        ))}
      </fieldset>

      {draft.on && (
        <>
          {preset.note && <p className="note">{preset.note}</p>}
          <div className="grid2">
            <div className="field">
              <label htmlFor="ai-address">Address</label>
              <input
                id="ai-address"
                value={draft.settings.address}
                placeholder="https://ai.example.com/v1"
                spellCheck={false}
                onChange={(e) => setSettings({ address: e.target.value })}
              />
              <small>
                Where requests go. Bazus adds {preset.service === "ollama" ? "/api/chat" : "/chat/completions"}.
              </small>
            </div>
            <div className="field">
              <label htmlFor="ai-model">Model name</label>
              <input
                id="ai-model"
                value={draft.settings.model}
                placeholder="Exactly as the provider lists it"
                spellCheck={false}
                onChange={(e) => setSettings({ model: e.target.value })}
              />
              <small>{preset.local ? "A model you have downloaded." : "Copy it from the provider's model list."}</small>
            </div>
          </div>
          {preset.key !== "none" && (
            <div className="field">
              <label htmlFor="ai-key">API key{preset.key === "optional" ? " (if your gateway needs one)" : ""}</label>
              <input
                id="ai-key"
                type="password"
                autoComplete="off"
                spellCheck={false}
                value={draft.key}
                placeholder={draft.hasKey ? "A key is saved. Type here to replace it." : "Paste the key"}
                onChange={(e) => set({ key: e.target.value })}
              />
              <small>
                {setup.pretend
                  ? "Demo: the key stays in this tab and is forgotten when you close it."
                  : "Kept in Windows Credential Manager under “Bazus”. Never in a file, never shown again."}
              </small>
            </div>
          )}
          {!local && (
            <label className="switch">
              <input
                type="checkbox"
                checked={draft.settings.allow_remote}
                onChange={(e) => setSettings({ allow_remote: e.target.checked })}
              />
              <span>
                <strong>Send evidence to {hostOf(draft.settings.address) || "this address"}</strong>
                <span>
                  Only when you ask about a problem, only that problem's evidence, with user names and addresses hidden.
                  Check your provider's terms for how they keep it.
                </span>
              </span>
            </label>
          )}
          <div className="buttons">
            <button
              type="button"
              className="button"
              disabled={gaps.length > 0 || test?.state === "working"}
              onClick={runTest}
            >
              Test the connection
            </button>
            {gaps.length > 0 && <span className="hint">Still needed: {gaps.join(", ")}.</span>}
            {test && (
              <p role="status" className={`result ${test.state}`}>
                {test.text}
              </p>
            )}
          </div>
        </>
      )}
    </div>
  );
}
