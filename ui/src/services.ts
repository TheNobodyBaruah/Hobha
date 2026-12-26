import type { ProviderKind } from './generated/ProviderKind'

/** What the page says about each kind of provider. The backend decides which need a key, and where they are. */
export const services: { kind: ProviderKind; name: string; hint?: string }[] = [
  { kind: 'nvidia', name: 'NVIDIA', hint: 'The free trial logs what it receives.' },
  { kind: 'openai', name: 'OpenAI' },
  { kind: 'anthropic', name: 'Anthropic' },
  { kind: 'gemini', name: 'Google Gemini' },
  { kind: 'deepseek', name: 'DeepSeek' },
  { kind: 'minimax', name: 'MiniMax' },
  { kind: 'openrouter', name: 'OpenRouter', hint: 'It passes the conversation on to the company behind each model.' },
  { kind: 'ollama', name: 'Ollama', hint: 'Runs models on this computer, so it needs no key.' },
  { kind: 'openai_compatible', name: 'Another service', hint: 'Any service that offers OpenAI\'s "Chat Completions" format.' },
]

/** The name to begin with. A service that Hobha does not know has to be named by the user. */
export const usualLabel = (kind: ProviderKind) =>
  kind === 'openai_compatible' ? '' : (services.find((service) => service.kind === kind)?.name ?? '')
