import { useState } from "react";
import {
  Button,
  TextField,
  NativeSelect,
  NativeSelectOption,
} from "@accord360/ui";
import type {
  Installation,
  SourceCommand,
  SourceResult,
} from "../../api/sources";
import { lookupLocation } from "./githubLocation";

type Request = (cmd: SourceCommand) => Promise<SourceResult>;
type Props = {
  installations: Installation[];
  perform: (operation: (read: Request) => Promise<void>) => Promise<void>;
  open: (result: SourceResult) => void;
  clearError: () => void;
};
export function GitHubProjectForm({
  installations,
  perform,
  open,
  clearError,
}: Props) {
  const [input, setInput] = useState("");
  const [chosen, setChosen] = useState("");
  const instance =
    installations.length === 1 ? installations[0].instance : chosen;
  const [result, setResult] =
    useState<Awaited<ReturnType<typeof lookupLocation>>>();
  function invalidate() {
    setResult(undefined);
    clearError();
  }
  function find(branch?: string) {
    invalidate();
    void perform(async (read) =>
      setResult(await lookupLocation(input, instance, read, branch)),
    );
  }
  return (
    <form
      className="github-location"
      onSubmit={(e) => {
        e.preventDefault();
        find();
      }}
    >
      <label>
        Agent360 project location
        <TextField
          autoComplete="off"
          spellCheck={false}
          placeholder="https://github.com/owner/repo/tree/main/apps/project"
          value={input}
          onChange={(e) => {
            invalidate();
            setInput(e.target.value);
          }}
        />
      </label>
      <p>
        Paste a GitHub folder link to the directory containing your project.
      </p>
      {installations.length > 1 && (
        <label>
          GitHub installation
          <NativeSelect
            value={instance}
            onChange={(e) => {
              invalidate();
              setChosen(e.target.value);
            }}
          >
            <NativeSelectOption value="">
              Choose an installation
            </NativeSelectOption>
            {installations.map((i) => (
              <NativeSelectOption key={i.instance} value={i.instance}>
                {i.installation} / {i.instance}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
      )}
      <Button type="submit" variant="secondary" disabled={!input || !instance}>
        Find project
      </Button>
      {result &&
        ("error" in result ? (
          <p role="alert">{result.error}</p>
        ) : "branches" in result ? (
          <div>
            <p>Which branch does this link use?</p>
            {result.branches.map((r) => (
              <Button
                type="button"
                variant="secondary"
                key={r.name}
                onClick={() => find(r.name)}
              >
                {r.name}
              </Button>
            ))}
          </div>
        ) : (
          result.projects.map((project) => (
            <div key={project.id} className="github-preview">
              <strong>
                {project.application} · {project.id}
              </strong>
              <p>
                {result.target.locator} · {result.target.branch}
              </p>
              <code>{project.root}</code>
              <code>{result.target.commit}</code>
              <Button
                type="button"
                onClick={() => {
                  const target = result.target;
                  invalidate();
                  void perform(async (read) =>
                    open(
                      await read({
                        action: "open",
                        target,
                        project: project.id,
                      }),
                    ),
                  );
                }}
              >
                Open project
              </Button>
            </div>
          ))
        ))}
      <strong>Or select manually</strong>
    </form>
  );
}
