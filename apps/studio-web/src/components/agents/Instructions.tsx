import { Textarea } from "@accord360/ui";
import { useState } from "react";
import { Button } from "@accord360/ui";
import Markdown from "react-markdown";
export function Instructions({
  value,
  change,
  editable,
  busy,
}: {
  value: string;
  change: (v: string) => void;
  editable: boolean;
  busy: boolean;
}) {
  const [preview, setPreview] = useState(!editable);
  return (
    <div className="instructions">
      <div>
        <h3>System instructions</h3>
        <Button
          size="sm"
          aria-pressed={!preview}
          variant={preview ? "ghost" : "secondary"}
          onClick={() => setPreview(false)}
        >
          Markdown
        </Button>
        <Button
          size="sm"
          aria-pressed={preview}
          variant={preview ? "secondary" : "ghost"}
          onClick={() => setPreview(true)}
        >
          Preview
        </Button>
      </div>
      {preview ? (
        <article aria-label="Instructions preview">
          <Markdown skipHtml disallowedElements={["img", "a"]} unwrapDisallowed>
            {value}
          </Markdown>
        </article>
      ) : (
        <Textarea
          aria-label="System instructions"
          rows={15}
          value={value}
          readOnly={!editable}
          disabled={busy}
          onChange={(e) => change(e.target.value)}
        />
      )}
    </div>
  );
}
