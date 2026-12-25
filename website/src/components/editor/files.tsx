"use client";

import { Download } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { type ExportedFile, type Format, ask } from "@/lib/engine";
import type { Recipe } from "./recipe";
import { zip } from "./zip";

/** Enough to recognise a file. The longest have more than ten thousand lines. */
const LINES = 400;

function save(files: ExportedFile[], folder: string) {
  const [first] = files;
  const blob = files.length === 1 ? new Blob([first!.text], { type: "text/plain" }) : zip(files);
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  link.download = files.length === 1 ? first!.path : `trueline-${folder}.zip`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}

/** The same design for every platform. */
export function Files({ recipe }: { recipe: Recipe }) {
  const [formats, setFormats] = useState<Format[]>([]);
  const [format, setFormat] = useState("tailwind");
  const [files, setFiles] = useState<ExportedFile[]>();
  const [open, setOpen] = useState(0);
  const [error, setError] = useState<string>();

  useEffect(() => {
    let wanted = true;
    const fail = (reason: Error) => wanted && setError(reason.message);
    setError(undefined);
    ask("formats").then((list) => wanted && setFormats(list), fail);
    ask("exportTo", format, recipe).then((list) => {
      if (!wanted) return;
      setFiles(list);
      setOpen(0);
    }, fail);
    return () => void (wanted = false);
  }, [format, recipe]);

  const file = files?.[open];
  const lines = file?.text.split("\n") ?? [];
  return (
    <div className="flex min-h-0 min-w-0 flex-col gap-stack-md p-8">
      <h3 className="text-heading-md">Or take the files</h3>
      <ToggleGroup size="sm" aria-label="Platform" value={[format]} onValueChange={([next]) => next && setFormat(next)} className="h-auto flex-wrap">
        {formats.map(({ name, title }) => (
          <ToggleGroupItem key={name} value={name} className="h-control-sm">
            {title}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      {error && <p className="text-body-sm text-danger-subtle-foreground">The files could not be made. {error}</p>}
      {file && files && (
        <>
          <div className="flex min-h-64 flex-1 flex-col overflow-hidden rounded-card border border-thin border-border">
            <div className="flex items-center border-b-thin border-border bg-muted px-1 py-1">
              <ToggleGroup size="sm" aria-label="File" value={[String(open)]} onValueChange={([next]) => next && setOpen(Number(next))}>
                {files.map(({ path }, i) => (
                  <ToggleGroupItem key={path} value={String(i)}>
                    {path}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </div>
            <pre
              tabIndex={0}
              aria-label={file.path}
              className="min-h-0 flex-1 overflow-auto p-inset-md text-code-md outline-none focus-visible:-outline-offset-2 focus-visible:outline-focus focus-visible:outline-ring focus-visible:outline-solid"
            >
              {lines.slice(0, LINES).join("\n")}
            </pre>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-inline-md">
            <p className="text-body-sm text-muted-foreground">
              {lines.length > LINES ? `The first ${LINES} of ${lines.length.toLocaleString("en")} lines.` : `${lines.length} lines.`}
            </p>
            <Button onClick={() => save(files, format)}>
              <Download aria-hidden />
              {files.length === 1 ? `Download ${file.path}` : `Download ${files.length} files`}
            </Button>
          </div>
        </>
      )}
    </div>
  );
}
