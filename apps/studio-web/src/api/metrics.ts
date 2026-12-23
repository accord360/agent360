import { api } from "./index";
export type HarnessMetrics =
  | { status: "disabled" | "unavailable" }
  | {
      status: "ok";
      end: number;
      seconds: number;
      rows: {
        operation: string;
        outcome: string;
        count: number;
        mean_ms: number | null;
      }[];
    };
export function getHarnessMetrics() {
  return api<HarnessMetrics>({ action: "harness-metrics" });
}
