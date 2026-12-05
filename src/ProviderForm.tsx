import { useState } from "react";
import { tauri, type ModelConfig, type Provider, type TestOutcome } from "./api";
import { i18n as t } from "./i18n";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

interface Props {
  seed: Provider | null;
  editing: string | null;
  busy: boolean;
  onSave: (provider: Provider) => Promise<void>;
  onCancel: () => void;
}

type ProbeState =
  | { kind: "idle" }
  | { kind: "running" }
  | { kind: "ready"; ids: string[] }
  | { kind: "failed"; message: string };

type TestState = { kind: "idle" } | { kind: "running" } | { kind: "done"; result: TestOutcome };

export function ProviderForm({ seed, editing, busy, onSave, onCancel }: Props) {
  const [id, setId] = useState(seed?.id ?? "");
  const [name, setName] = useState(seed?.name ?? "");
  const [baseUrl, setBaseUrl] = useState(seed?.baseUrl ?? "");
  const [api, setApi] = useState(seed?.api ?? "");
  const [apiKey, setApiKey] = useState(seed?.apiKey ?? "");
  const [models, setModels] = useState<ModelConfig[]>(seed?.models ?? []);
  const [probe, setProbe] = useState<ProbeState>({ kind: "idle" });
  const [test, setTest] = useState<TestState>({ kind: "idle" });
  const [note, setNote] = useState<string | null>(null);

  const provider = (): Provider => ({
    ...(seed ?? {}),
    id: id.trim(),
    name: name.trim() || null,
    baseUrl: baseUrl.trim() || null,
    api: api.trim() || null,
    apiKey: apiKey.trim() || null,
    models,
  });

  const runProbe = async () => {
    if (!baseUrl.trim()) {
      setNote("先填写接口地址");
      return;
    }
    setNote(null);
    setProbe({ kind: "running" });
    try {
      setProbe({ kind: "ready", ids: await tauri.fetchModels(baseUrl.trim(), apiKey) });
    } catch (e) {
      setProbe({ kind: "failed", message: String(e) });
    }
  };

  const runTest = async () => {
    const model = models[0];
    if (!model) {
      setNote(t.testNeedsModel);
      return;
    }
    setNote(null);
    setTest({ kind: "running" });
    try {
      setTest({ kind: "done", result: await tauri.test(provider(), model.id) });
    } catch (e) {
      setTest({
        kind: "done",
        result: { chat: String(e), chatOk: false, tools: null, toolsOk: false },
      });
    }
  };

  const addModel = async (modelId: string) => {
    if (models.some((m) => m.id === modelId)) return;
    setModels([...models, await tauri.defaultModel(modelId)]);
  };

  return (
    <Card className="max-w-2xl">
      <CardHeader>
        <CardTitle>{editing ? `${t.edit} — ${editing}` : t.add}</CardTitle>
      </CardHeader>
      <CardContent>
        <div className="grid gap-2">
          <Label htmlFor="f-id">{t.fieldId}</Label>
          <Input id="f-id" value={id} onChange={(e) => setId(e.target.value)} placeholder="my-gateway" />
        </div>
        <div className="grid gap-2">
          <Label htmlFor="f-name">{t.fieldName}</Label>
          <Input id="f-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="My Gateway" />
        </div>
        <div className="grid gap-2">
          <Label htmlFor="f-base">{t.fieldBaseUrl}</Label>
          <Input
            id="f-base"
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            placeholder="https://api.example.com/v1"
          />
        </div>
        <div className="grid gap-2">
          <Label htmlFor="f-api">{t.fieldApi}</Label>
          <Input id="f-api" value={api} onChange={(e) => setApi(e.target.value)} placeholder="openai-completions" />
        </div>
        <div className="grid gap-2">
          <Label htmlFor="f-key">{t.fieldApiKey}</Label>
          <Input id="f-key" type="password" value={apiKey} onChange={(e) => setApiKey(e.target.value)} />
        </div>
        <p className="text-xs text-muted-foreground">{t.hintApiKey}</p>

        <div className="grid gap-2">
          <p className="text-sm font-medium">{t.models}</p>
          {models.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t.noModels}</p>
          ) : (
            <ul className="flex flex-col gap-1">
              {models.map((m) => (
                <li key={m.id} className="flex items-center justify-between rounded-md border px-2 py-1">
                  <span className="font-mono text-sm">{m.id}</span>
                  <Button size="xs" variant="ghost" onClick={() => setModels(models.filter((x) => x.id !== m.id))}>
                    {t.remove}
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="flex gap-2">
          <Button variant="outline" disabled={busy || probe.kind === "running"} onClick={() => void runProbe()}>
            {t.probe}
          </Button>
          <Button variant="outline" disabled={busy || test.kind === "running"} onClick={() => void runTest()}>
            {t.test}
          </Button>
        </div>

        {probe.kind === "running" && <p className="text-sm text-muted-foreground">{t.probeRunning}</p>}
        {probe.kind === "failed" && (
          <Alert variant="destructive">
            <AlertDescription>{probe.message}</AlertDescription>
          </Alert>
        )}
        {probe.kind === "ready" && (
          <ul className="flex flex-col gap-1">
            {probe.ids.map((modelId) => (
              <li key={modelId} className="flex items-center justify-between rounded-md border px-2 py-1">
                <span className="font-mono text-sm">{modelId}</span>
                <Button size="xs" variant="ghost" onClick={() => void addModel(modelId)}>
                  {t.addModel}
                </Button>
              </li>
            ))}
          </ul>
        )}

        {test.kind === "running" && <p className="text-sm text-muted-foreground">{t.testRunning}</p>}
        {test.kind === "done" && (
          <Alert variant={test.result.chatOk ? "default" : "destructive"}>
            <AlertDescription>
              {t.testChat}: {test.result.chat}
              {test.result.tools && ` · ${t.testTools}: ${test.result.tools}`}
            </AlertDescription>
          </Alert>
        )}

        {note && (
          <Alert variant="destructive">
            <AlertDescription>{note}</AlertDescription>
          </Alert>
        )}
      </CardContent>
      <CardFooter>
        <Button disabled={busy} onClick={() => void onSave(provider())}>
          {t.save}
        </Button>
        <Button variant="outline" onClick={onCancel}>
          {t.back}
        </Button>
      </CardFooter>
    </Card>
  );
}
