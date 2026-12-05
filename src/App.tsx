import { useCallback, useEffect, useMemo, useState } from "react";
import { tauri, type LoadState, type Provider } from "./api";
import { i18n as t } from "./i18n";
import { ProviderForm } from "./ProviderForm";
import { YamlEditor } from "./YamlEditor";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Server } from "lucide-react";
import {
  Sidebar,
  SidebarContent,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarInset,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarProvider,
  SidebarTrigger,
} from "@/components/ui/sidebar";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

type Panel = "list" | "form" | "yaml";

/** Sidebar entries. Add one here and a matching branch in `body()`. */
const NAV = [{ key: "providers", label: t.navProviders, icon: Server }] as const;
type NavKey = (typeof NAV)[number]["key"];

export function App() {
  const [state, setState] = useState<LoadState | null>(null);
  const [section, setSection] = useState<NavKey>("providers");
  const [panel, setPanel] = useState<Panel>("list");
  const [seed, setSeed] = useState<Provider | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [status, setStatus] = useState<{ text: string; error: boolean } | null>(null);
  const [pendingDelete, setPendingDelete] = useState<Provider | null>(null);
  const [busy, setBusy] = useState(false);

  const reload = useCallback(async () => {
    setState(await tauri.load());
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  const providers = state?.providers ?? [];
  const totalModels = useMemo(
    () => providers.reduce((n, p) => n + p.models.length, 0),
    [providers],
  );

  const openForm = (provider: Provider | null, editingId: string | null) => {
    setSeed(provider);
    setEditing(editingId);
    setPanel("form");
    setStatus(null);
  };

  const openDuplicate = (p: Provider) => {
    let candidate = `${p.id}-copy`;
    let n = 2;
    while (providers.some((x) => x.id === candidate)) {
      candidate = `${p.id}-copy${n}`;
      n += 1;
    }
    openForm({ ...p, id: candidate }, null);
  };

  const save = async (provider: Provider) => {
    if (busy) return;
    if (!provider.id) {
      setStatus({ text: t.idRequired, error: true });
      return;
    }
    if (editing !== provider.id && providers.some((p) => p.id === provider.id)) {
      setStatus({ text: t.idTaken(provider.id), error: true });
      return;
    }
    setBusy(true);
    try {
      await tauri.save(provider);
      await reload();
      setPanel("list");
      setStatus({ text: t.saved, error: false });
    } catch (e) {
      setStatus({ text: String(e), error: true });
    } finally {
      setBusy(false);
    }
  };

  const remove = async (id: string) => {
    setBusy(true);
    setPendingDelete(null);
    try {
      await tauri.remove(id);
      await reload();
      setStatus({ text: t.deleted, error: false });
    } catch (e) {
      setStatus({ text: String(e), error: true });
    } finally {
      setBusy(false);
    }
  };

  const body = () => {
    if (!state) return <p className="text-sm text-muted-foreground">{t.loading}</p>;

    if (panel === "form") {
      return (
        <ProviderForm
          // Remount whenever the target provider changes, otherwise its internal
          // field state survives a form → list → form round trip.
          key={editing ?? seed?.id ?? "new"}
          seed={seed}
          editing={editing}
          busy={busy}
          onSave={save}
          onCancel={() => setPanel("list")}
        />
      );
    }
    if (panel === "yaml") {
      return (
        <YamlEditor
          busy={busy}
          onSave={async (yaml) => {
            setBusy(true);
            try {
              await tauri.saveYaml(yaml);
              await reload();
              setPanel("list");
              setStatus({ text: t.saved, error: false });
            } catch (e) {
              setStatus({ text: String(e), error: true });
            } finally {
              setBusy(false);
            }
          }}
          onCancel={() => setPanel("list")}
        />
      );
    }

    if (state.error) {
      return (
        <Alert variant="destructive">
          <AlertTitle>{t.parseError}</AlertTitle>
          <AlertDescription>{state.error}</AlertDescription>
        </Alert>
      );
    }
    if (providers.length === 0) {
      return <p className="text-sm">{state.missing ? t.emptyNoFile : t.emptyNoProviders}</p>;
    }
    return (
      <div className="flex flex-col gap-3">
        <p className="text-sm text-muted-foreground">{t.summary(providers.length, totalModels)}</p>
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>{t.colId}</TableHead>
              <TableHead>{t.colName}</TableHead>
              <TableHead>{t.colBaseUrl}</TableHead>
              <TableHead>{t.colApi}</TableHead>
              <TableHead className="text-right">{t.colModels}</TableHead>
              <TableHead className="w-[190px]">{t.colActions}</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {providers.map((p) => (
              <TableRow key={p.id}>
                <TableCell className="font-mono">{p.id}</TableCell>
                <TableCell className="max-w-[200px] truncate" title={p.name ?? ""}>
                  {p.parseError ? t.unparsable : (p.name ?? "—")}
                </TableCell>
                <TableCell className="max-w-[320px] truncate" title={p.baseUrl ?? ""}>
                  {p.baseUrl ?? "—"}
                </TableCell>
                <TableCell className="max-w-[180px] truncate">{p.api ?? "—"}</TableCell>
                <TableCell className="text-right">{p.models.length}</TableCell>
                <TableCell>
                  <div className="flex gap-1">
                    <Button
                      size="xs"
                      variant="outline"
                      disabled={busy || Boolean(p.parseError)}
                      onClick={() => openForm(p, p.id)}
                    >
                      {t.edit}
                    </Button>
                    <Button
                      size="xs"
                      variant="outline"
                      disabled={busy || Boolean(p.parseError)}
                      onClick={() => openDuplicate(p)}
                    >
                      {t.copy}
                    </Button>
                    <Button
                      size="xs"
                      variant="destructive"
                      disabled={busy}
                      onClick={() => setPendingDelete(p)}
                    >
                      {t.delete}
                    </Button>
                  </div>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    );
  };

  return (
    <SidebarProvider>
      <Sidebar>
        <SidebarHeader>
          <h1 className="px-2 text-base font-semibold">{t.appTitle}</h1>
        </SidebarHeader>
        <SidebarContent>
          <SidebarGroup>
            <SidebarGroupContent>
              <SidebarMenu>
                {NAV.map((item) => (
                  <SidebarMenuItem key={item.key}>
                    <SidebarMenuButton
                      isActive={item.key === section}
                      onClick={() => setSection(item.key)}
                    >
                      <item.icon />
                      <span>{item.label}</span>
                    </SidebarMenuButton>
                  </SidebarMenuItem>
                ))}
              </SidebarMenu>
            </SidebarGroupContent>
          </SidebarGroup>
        </SidebarContent>
      </Sidebar>

      <SidebarInset className="min-w-0">
        <header className="flex items-center justify-between gap-4 border-b px-6 py-3">
          <div className="flex items-center gap-2">
            <SidebarTrigger />
            <h2 className="text-lg font-semibold">{t.sectionProviders}</h2>
          </div>
          <div className="flex gap-2">
            <Button
              variant="outline"
              onClick={() => {
                void reload();
                setStatus(null);
              }}
            >
              {t.reload}
            </Button>
            <Button
              variant="outline"
              onClick={() => {
                setPanel("yaml");
                setStatus(null);
              }}
            >
              {t.advancedYaml}
            </Button>
            <Button onClick={() => openForm(null, null)}>{t.add}</Button>
          </div>
        </header>

        {status && (
          <div className="px-6 pt-3">
            <Alert variant={status.error ? "destructive" : "default"}>
              <AlertDescription>{status.text}</AlertDescription>
            </Alert>
          </div>
        )}

        <main className="flex-1 px-6 py-4">{body()}</main>

        <footer className="border-t px-6 py-2 text-xs text-muted-foreground">
          {t.filePath}: {state?.path ?? "…"}
        </footer>
      </SidebarInset>

      <AlertDialog
        open={pendingDelete !== null}
        onOpenChange={(open) => {
          if (!open) setPendingDelete(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.confirmDeleteTitle}</AlertDialogTitle>
            <AlertDialogDescription>
              {pendingDelete ? t.confirmDeleteBody(pendingDelete.id) : ""}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.cancel}</AlertDialogCancel>
            <AlertDialogAction onClick={() => pendingDelete && void remove(pendingDelete.id)}>
              {t.confirm}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </SidebarProvider>
  );
}
