import { Checkbox } from "@accord360/ui";
import { Globe, Hash, Radio } from "lucide-react";
import { title } from "../../triggeredWorkflows";
import "./SurfaceChoices.css";

export function SurfaceName({ id }: { id: string }) {
  const Icon = id === "web" ? Globe : id === "slack" ? Hash : Radio;
  return (
    <>
      <Icon size={17} aria-hidden="true" />
      <span className="destination-name">{id === "web" || id === "slack" ? title(id) : id}</span>
    </>
  );
}

export function SurfaceChoices({
  options, selected, change, required = false,
}: {
  options: string[];
  selected: string[];
  change: (ids: string[]) => void;
  required?: boolean;
}) {
  return (
    <fieldset className="surface-choices">
      <legend>Surfaces{!required && <small> · Optional</small>}</legend>
      {options.length ? (
        <div>
          {options.map((id) => (
            <label key={id}>
              <Checkbox
                checked={selected.includes(id)}
                onCheckedChange={(checked) =>
                  change(options.filter((item) =>
                    item === id ? checked === true : selected.includes(item),
                  ))
                }
              />
              <SurfaceName id={id} />
            </label>
          ))}
        </div>
      ) : (
        <p>Register a surface in the SDK project to accept messages.</p>
      )}
      {selected.some((id) => /(^|[-_])slack($|[-_])/i.test(id)) && (
        <p>
          Each live Slack connection needs its own registered surface ID and bot installation.
          Selecting a surface here does not connect an existing bot to another agent.
        </p>
      )}
    </fieldset>
  );
}
