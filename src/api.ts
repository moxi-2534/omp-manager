export interface ModelConfig {
  id: string;
  name?: string | null;
  reasoning?: boolean | null;
  input?: string[] | null;
  contextWindow?: number | null;
  maxTokens?: number | null;
}

export interface Provider {
  id: string;
  name?: string | null;
  baseUrl?: string | null;
  api?: string | null;
  apiKey?: string | null;
  models: ModelConfig[];
  parseError?: string | null;
}

export interface LoadState {
  path: string;
  missing: boolean;
  error: string | null;
  providers: Provider[];
}

export interface TestOutcome {
  chat: string;
  chatOk: boolean;
  tools: string | null;
  toolsOk: boolean;
}

type Command =
  | "load_models"
  | "read_yaml"
  | "save_provider"
  | "delete_provider"
  | "save_yaml"
  | "fetch_models"
  | "test_provider"
  | "default_model";

declare global {
  interface Window {
    __TAURI__: { core: { invoke: (cmd: Command, args?: unknown) => Promise<unknown> } };
  }
}

const invoke = <T,>(cmd: Command, args?: unknown): Promise<T> =>
  window.__TAURI__.core.invoke(cmd, args) as Promise<T>;

export const tauri = {
  load: (): Promise<LoadState> => invoke("load_models"),
  readYaml: (): Promise<string> => invoke("read_yaml"),
  save: (provider: Provider): Promise<void> => invoke("save_provider", { provider }),
  remove: (id: string): Promise<void> => invoke("delete_provider", { id }),
  saveYaml: (yaml: string): Promise<void> => invoke("save_yaml", { yaml }),
  fetchModels: (baseUrl: string, apiKey: string): Promise<string[]> =>
    invoke("fetch_models", { baseUrl, apiKey }),
  test: (provider: Provider, model: string): Promise<TestOutcome> =>
    invoke("test_provider", { provider, model }),
  defaultModel: (modelId: string): Promise<ModelConfig> => invoke("default_model", { modelId }),
};
