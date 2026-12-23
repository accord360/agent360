import { useState, useEffect, useRef } from "react";
import { api } from "../../api";
import { SourceEditor } from "./SourceEditor";

export function Source({
  component,
  generation,
  dirty,
}: {
  component: string;
  generation: number;
  dirty: (value: boolean) => void;
}) {
  const [files, setFiles] = useState<{ path: string; content: string }[]>();
  const [error, setError] = useState("");
  const ticket = useRef("");
  useEffect(() => {
    let current = true;
    api<{ files: { path: string; content: string }[] }>({
      action: "source-files",
      key: component,
      base: generation,
    })
      .then((r) => {
        if (current) setFiles(r.files);
      })
      .catch((e) => {
        if (current) setError(e.message);
      });
    return () => {
      current = false;
    };
  }, [component, generation]);
  if (error) return <p role="alert">{error}</p>;
  if (!files) return <p>Reading project bindings…</p>;
  if (!files.length)
    return <p>No editable source file registered for this component.</p>;
  return (
    <>
      <p>
        Local source · {component} · generation {generation}. Edits affect the
        entire file. Browser-only trigger drafts stay local.
      </p>
      <SourceEditor
        files={files}
        dirty={dirty}
        onReview={async (path, original, next) => {
          ticket.current = (
            await api<{ ticket: string }>({
              action: "source-review",
              key: component,
              base: generation,
              config: { path, original, next },
            })
          ).ticket;
        }}
        onSave={async (path, original, next) => {
          await api({
            action: "source-save",
            key: component,
            base: generation,
            config: { path, original, next },
            ticket: ticket.current,
          });
        }}
      />
    </>
  );
}
