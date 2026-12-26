import { ModelSelector, modelLabel } from "./ModelSelector";
import { Button } from "@accord360/ui";
import { useState } from "react";
import { api, type Detail, type Rights } from "../../api";

export function AgentModel({
  detail,
  rights,
  blocked,
  model,
  select,
  published,
}: {
  detail: Detail;
  rights: Rights;
  blocked: boolean;
  model: string;
  select: (s: string) => void;
  published: () => Promise<void>;
}) {
  const [review, setReview] = useState<{ id: string; model: string }>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const choices = detail.choices ?? [];
  const permitted =
    rights.edit &&
    rights.preview &&
    rights.publish &&
    (choices.length > 1 ||
      (choices.length > 0 && !choices.includes(detail.model!)));
  const changed = model !== detail.model;
  async function submit() {
    setBusy(true);
    setError("");
    try {
      if (review?.model === model) {
        await api({ action: "publish", id: review.id });
        await published();
      } else {
        const key = "model/" + detail.component.id;
        const draft = await api<{ id: string }>({
          action: "save",
          key,
          config: { model },
          base: detail.generation,
        });
        const preview = await api<{
          key: string;
          base: number;
          after: { model: string };
        }>({ action: "preview", id: draft.id });
        if (
          preview.key !== key ||
          preview.base !== detail.generation ||
          preview.after.model !== model
        )
          throw Error("Reload and review the model selection.");
        setReview({ id: draft.id, model });
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Model update failed.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="agent-model">
      <label>
        Model
        <ModelSelector
          label="Model"
          profiles={detail.profiles}
          choices={choices}
          model={model}
          disabled={!permitted || busy || blocked}
          select={(id) => {
            select(id);
            setReview(undefined);
            setError("");
          }}
        />
      </label>
      <small>
        {!choices.length
          ? null
          : choices.length < 2
            ? "Only one model is configured for this agent."
            : "Model changes are published separately for this agent."}
      </small>
      {changed && (
        <footer className="model-action">
          <span>
            {modelLabel(detail.model!, detail.profiles)} →{" "}
            {modelLabel(model, detail.profiles)}
          </span>
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => {
              select(detail.model!);
              setReview(undefined);
              setError("");
            }}
          >
            Cancel model change
          </Button>
          <Button
            disabled={!permitted || !choices.includes(model) || blocked || busy}
            onClick={submit}
          >
            {review?.model === model ? "Publish model" : "Review and save"}
          </Button>
        </footer>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
