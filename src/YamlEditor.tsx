import { useEffect, useState } from "react";
import { tauri } from "./api";
import { i18n as t } from "./i18n";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Textarea } from "@/components/ui/input";

interface Props {
  busy: boolean;
  onSave: (yaml: string) => Promise<void>;
  onCancel: () => void;
}

export function YamlEditor({ busy, onSave, onCancel }: Props) {
  const [yaml, setYaml] = useState<string | null>(null);

  useEffect(() => {
    void tauri.readYaml().then(setYaml);
  }, []);

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t.advancedYaml}</CardTitle>
      </CardHeader>
      <CardContent>
        {yaml === null ? (
          <p className="text-sm text-muted-foreground">{t.yamlLoading}</p>
        ) : (
          <Textarea
            value={yaml}
            onChange={(e) => setYaml(e.target.value)}
            spellCheck={false}
            className="min-h-[480px]"
          />
        )}
      </CardContent>
      <CardFooter>
        <Button disabled={busy || yaml === null} onClick={() => void onSave(yaml ?? "")}>
          {t.save}
        </Button>
        <Button variant="outline" onClick={onCancel}>
          {t.back}
        </Button>
      </CardFooter>
    </Card>
  );
}
