import { NativeSelect, NativeSelectOption, Textarea } from "@accord360/ui";
import { useState, useRef, useEffect } from "react";
import { Button } from "@accord360/ui";
import "./SourceEditor.css";

type SourceFile = { path: string; content: string };
export type SourceEditorProps = {
  files: SourceFile[];
  dirty: (value: boolean) => void;
  onReview: (path: string, original: string, next: string) => Promise<void>;
  onSave: (path: string, original: string, next: string) => Promise<void>;
};

export function Changes({ original, next }: { original: string; next: string }) {
  const before = original.split("\n"),
    after = next.split("\n");
  let start = 0,
    end = 0;
  const limit = Math.min(before.length, after.length);
  while (start < limit && before[start] === after[start]) start++;
  while (
    end < limit - start &&
    before[before.length - end - 1] === after[after.length - end - 1]
  )
    end++;
  return (
    <div className="se-changes" tabIndex={0} aria-label="Proposed changes">
      <div>
        From line {start + 1} · {before.length - start - end} removed ·{" "}
        {after.length - start - end} added
      </div>
      {[before, after].map((lines, i) => (
        <div key={i} className={i ? "se-added" : "se-removed"}>
          {lines.slice(start, lines.length - end).map((line, index) => (
            <div key={index}>
              {i ? "+" : "−"} {start + index + 1} {line.replace(/\r$/, "␍")}
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

export function SourceEditor({
  files,
  onSave,
  onReview,
  dirty,
}: SourceEditorProps) {
  const [selected, select] = useState("");
  const [draft, setDraft] = useState<{
    path: string;
    original: string;
    next: string;
  } | null>(null);
  const [saved, setSaved] = useState(
    new Map<string, { original: string; next: string }>(),
  );
  const [review, setReview] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const gutter = useRef<HTMLDivElement>(null);
  const file =
    files.find((f) => f.path === (draft?.path ?? selected)) ??
    (draft ? undefined : files[0]);
  const path = draft?.path ?? file?.path ?? "";
  const last = saved.get(path);
  const source =
    last && file?.content === last.original ? last.next : file?.content;
  const original = draft?.original ?? source ?? "";
  const value = draft?.next ?? original;
  const conflict = !!draft && source !== original;
  useEffect(() => {
    if (!draft) return;
    function warn(event: BeforeUnloadEvent) {
      event.preventDefault();
      event.returnValue = true;
    }
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [draft]);
  useEffect(() => {
    setSaved((previous) => {
      const updated = new Map(previous);
      for (const f of files)
        if (updated.get(f.path)?.original !== f.content) updated.delete(f.path);
      return updated.size === previous.size ? previous : updated;
    });
  }, [files]);
  function reset() {
    setDraft(null);
    setReview(false);
    setError("");
  }
  async function save() {
    if (!draft || busy || conflict || !review) return;
    setBusy(true);
    setError("");
    try {
      await onSave(path, original, value);
      setNeedsBuild(true);
      setSaved((prev) => new Map(prev).set(path, { original, next: value }));
      reset();
    } catch (e) {
      setError(
        e instanceof Error && e.message
          ? e.message
          : "Save failed. Check for newer source and retry.",
      );
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    dirty(!!draft);
    return () => dirty(false);
  }, [!!draft, dirty]);
  async function preview() {
    if (!draft || busy) return;
    setBusy(true);
    setError("");
    try {
      await onReview(path, original, value);
      setReview(true);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Source unavailable.");
    } finally {
      setBusy(false);
    }
  }
  const [needsBuild, setNeedsBuild] = useState(false);
  if (!file && !draft) return <p>No source files available.</p>;
  return (
    <section className="source-editor" aria-label="Source editor">
      <div className="se-bar">
        <NativeSelect
          aria-label="Source file"
          value={path}
          disabled={busy}
          onChange={(e) => {
            if (
              draft &&
              !window.confirm("Discard unsaved changes to " + path + "?")
            )
              return;
            select(e.target.value);
            reset();
          }}
        >
          {!file && (
            <NativeSelectOption value={path}>
              {path} (missing)
            </NativeSelectOption>
          )}
          {files.map((f) => (
            <NativeSelectOption key={f.path} value={f.path}>
              {f.path}
            </NativeSelectOption>
          ))}
        </NativeSelect>
        <small role="status">
          {busy ? "Saving…" : draft ? "Unsaved changes" : "No pending edits"}
        </small>
      </div>
      {conflict && (
        <div role="alert">
          The source changed or was removed. Copy your edits before discarding
          them to load the latest source.
        </div>
      )}
      {review ? (
        <Changes original={original} next={value} />
      ) : (
        <div className="se-code" key={path}>
          <div aria-hidden="true" ref={gutter}>
            {Array.from(
              { length: value.split("\n").length },
              (_, i) => i + 1,
            ).join("\n")}
          </div>
          <Textarea
            aria-label={"Edit " + path}
            disabled={busy}
            spellCheck={false}
            autoCapitalize="off"
            autoCorrect="off"
            wrap="off"
            value={value}
            onScroll={(e) => {
              if (gutter.current)
                gutter.current.scrollTop = e.currentTarget.scrollTop;
            }}
            onChange={(e) => {
              const raw = e.target.value;
              const next =
                original.includes("\r\n") && !/(^|[^\r])\n/.test(original)
                  ? raw.replaceAll("\n", "\r\n")
                  : raw;
              select(path);
              setDraft(next === original ? null : { path, original, next });
              setError("");
            }}
          />
        </div>
      )}
      {error && <div role="alert">{error}</div>}
      <div className="se-bar">
        {needsBuild && (
          <small role="status">Source saved. Rebuild to apply changes.</small>
        )}
        {review ? (
          <>
            <Button
              type="button"
              size="sm"
              variant="secondary"
              disabled={busy}
              onClick={() => setReview(false)}
            >
              Back to editor
            </Button>
            <Button
              type="button"
              size="sm"
              disabled={busy || conflict}
              onClick={save}
            >
              Confirm save
            </Button>
          </>
        ) : (
          <>
            {draft && (
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={() => {
                  if (
                    window.confirm("Discard unsaved changes to " + path + "?")
                  )
                    reset();
                }}
              >
                Discard
              </Button>
            )}
            <Button
              type="button"
              size="sm"
              disabled={busy || !draft || conflict}
              onClick={preview}
            >
              Review changes
            </Button>
          </>
        )}
      </div>
    </section>
  );
}
