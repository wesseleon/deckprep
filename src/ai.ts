import type { SecretName } from "./api";

/** The AIs Fix Names can use. Windows' own AI runs through Foundry Local, which speaks the OpenAI API. */
export const AI: { id: string; name: string; secret?: SecretName; model: string; url: string; server?: boolean; oneClick?: boolean; note: string; placeholder?: string; only?: string; brand?: string; local?: boolean }[] = [
  { id: "apple", name: "Apple Intelligence", model: "", url: "", only: "macos", local: true, note: "Runs on this Mac with Apple’s on-device model. No key, and nothing leaves your computer." },
  { id: "claude", name: "Claude", brand: "claude", secret: "anthropicApiKey", model: "claude-opus-5-6", url: "", placeholder: "sk-ant-…", note: "Key from platform.claude.com. Claude Opus 5.6 needs 30-day data retention; use claude-opus-5-5 under zero data retention." },
  { id: "openai", name: "ChatGPT", brand: "openai", secret: "openaiApiKey", model: "gpt-5", url: "https://api.openai.com/v1", note: "Continue with ChatGPT to use your Plus or Pro plan, or use a key from platform.openai.com." },
  { id: "gemini", name: "Gemini", brand: "gemini", secret: "geminiApiKey", model: "gemini-2.5-flash", url: "https://generativelanguage.googleapis.com/v1beta/openai", note: "Key from aistudio.google.com." },
  { id: "openrouter", name: "OpenRouter", brand: "openrouter", secret: "openrouterApiKey", model: "openrouter/auto", url: "https://openrouter.ai/api/v1", oneClick: true, note: "One account for Claude, ChatGPT, Gemini, Mistral and more. Sign in and the key is saved for you." },
  { id: "mistral", name: "Mistral", brand: "mistral", secret: "mistralApiKey", model: "mistral-medium-latest", url: "https://api.mistral.ai/v1", note: "Key from console.mistral.ai, the same one Mistral Vibe uses." },
  { id: "foundry", name: "Windows AI (Foundry Local)", model: "phi-4-mini", url: "http://localhost:5273/v1", server: true, only: "windows", local: true, note: "Runs on this PC. Install Foundry Local (winget install Microsoft.FoundryLocal), then run “foundry model run phi-4-mini”. “foundry service status” shows the address." },
  { id: "ollama", name: "Ollama (on this computer)", brand: "ollama", local: true, model: "llama3.2", url: "http://localhost:11434/v1", server: true, note: "Runs on this computer. Nothing leaves it." },
  { id: "lmstudio", name: "LM Studio (on this computer)", brand: "lmstudio", local: true, model: "", url: "http://localhost:1234/v1", server: true, note: "Start the server in LM Studio’s Developer tab. Nothing leaves your computer." },
  { id: "omlx", name: "oMLX (on this Mac)", secret: "omlxApiKey", model: "", url: "http://127.0.0.1:8000/v1", server: true, only: "macos", local: true, note: "Runs on this Mac with MLX. The key is in oMLX’s settings; the model is the name oMLX lists. Nothing leaves your computer." },
  { id: "custom", name: "Other (OpenAI-compatible)", secret: "customApiKey", model: "", url: "", server: true, note: "Any server that speaks the OpenAI chat API, such as OpenRouter, Groq or a local agent." },
];

/** A short name for tiles: “Ollama (on this computer)” → “Ollama”. */
export const shortName = (name: string) => name.replace(/\s*\(.*\)$/, "");
