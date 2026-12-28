import { useState } from "react";
import {
  Button,
  Dialog,
  DialogContent,
  DialogTitle,
  DialogTrigger,
  useThemeAttributes,
} from "@accord360/ui";
import { CalendarClock } from "lucide-react";
import { api } from "../../api";

type Fire = {
  run: string;
  at_ms: number;
  status: string | null;
  attempts: number;
  skipped: boolean;
};
type Schedule = {
  id: string;
  workflow: string;
  paused: boolean;
  completed: boolean;
  removed: boolean;
  has_more: boolean;
  history: Fire[];
};

export function RuntimeSchedules() {
  const theme = useThemeAttributes();
  const [items, setItems] = useState<Schedule[]>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function load(item?: Schedule, older = false) {
    setBusy(true);
    setError("");
    try {
      if (item && older) {
        const page = await api<Schedule>({
          action: "schedule-history",
          id: item.id,
          base: item.history.length,
        });
        const history = [
          ...new Map([...item.history, ...page.history].map((f) => [f.run, f])).values(),
        ];
        setItems((current) =>
          current?.map((row) => row.id === page.id ? { ...page, history } : row),
        );
      } else {
        if (item) {
          await api({
            action: "schedule-status",
            id: item.id,
            config: { paused: !item.paused },
          });
        }
        setItems(await api<Schedule[]>({ action: "schedule-list" }));
      }
    } catch {
      setItems(undefined);
      setError("Schedule controls are unavailable. Check this deployment and your access.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog onOpenChange={(open) => {
      if (open && !busy) void load();
    }}>
      <DialogTrigger asChild>
        <Button variant="ghost">
          <CalendarClock size={16} />
          Runtime schedules
        </Button>
      </DialogTrigger>
      <DialogContent
        {...theme}
        className={theme.className + " create-dialog schedule-dialog"}
        aria-describedby={undefined}
      >
        <DialogTitle>Runtime schedules</DialogTitle>
        <section aria-label="Schedules" aria-busy={busy}>
          <Button variant="secondary" disabled={busy} onClick={() => void load()}>
            {busy ? "Loading…" : "Refresh schedules"}
          </Button>
          {error && <p role="alert">{error}</p>}
          {items?.length === 0 && <p>No visible schedules.</p>}
          {items?.map((row) => (
            <details key={row.id}>
              <summary>
                {row.id} · {row.workflow} ·{" "}
                {row.removed ? "Removed" : row.completed ? "Completed" : row.paused ? "Paused" : "Active"}
              </summary>
              {!row.removed && !row.completed && (
                <Button disabled={busy} onClick={() => void load(row)}>
                  {row.paused ? "Resume" : "Pause"} {row.id}
                </Button>
              )}
              <ol>
                {row.history.map((f) => (
                  <li key={f.run}>
                    <time>{new Date(f.at_ms).toISOString()}</time> · {f.run} ·{" "}
                    {f.status ?? (f.skipped ? "Skipped" : "Pending")} · {f.attempts} publication attempts
                  </li>
                ))}
              </ol>
              {row.has_more && (
                <Button disabled={busy} variant="ghost" onClick={() => void load(row, true)}>
                  Older occurrences
                </Button>
              )}
            </details>
          ))}
        </section>
      </DialogContent>
    </Dialog>
  );
}
