import { useEffect, useState } from "react";
import { rules, type Case, type Evaluation } from "../../evaluations";

function validRecord(row: Case | Evaluation, cases: boolean) {
  if (!row || typeof row.id !== "string" || typeof row.name !== "string") return false;
  return cases ? "format" in row && (row.format === "text" || row.format === "json") &&
    typeof row.input === "string" && typeof row.evalId === "string" :
    "rule" in row && Object.hasOwn(rules, row.rule) && typeof row.expected === "string";
}

// Save definitions only. Provider responses and trace evidence stay in memory.
export function useLibrary<T extends Case | Evaluation>(scope: string, component?: string) {
  const key = "agent360.tests.v1." + JSON.stringify([scope, component]);
  const [rows, setRows] = useState<T[]>([]);
  const [error, setError] = useState("");
  const [ready, setReady] = useState(false);
  useEffect(() => {
    function read() {
      try {
        const stored = JSON.parse(localStorage.getItem(key) ?? "[]");
        if (!Array.isArray(stored) || !stored.every(r => validRecord(r, !!component)))
          throw Error();
        setRows(stored);
        setReady(true);
        setError("");
      } catch {
        setReady(false);
        setRows([]);
        setError("Could not read this browser’s saved definitions.");
      }
    }
    function changed(e: StorageEvent) { if (e.key === key || !e.key) read(); }
    read();
    window.addEventListener("storage", changed);
    return () => window.removeEventListener("storage", changed);
  }, [key, component]);
  function save(next: T[]) {
    if (!ready) return false;
    try {
      localStorage.setItem(key, JSON.stringify(next));
      setRows(next);
      setError("");
      return true;
    } catch {
      setError("Could not save in this browser. Check available storage.");
      return false;
    }
  }
  return { rows, ready, save, error };
}
