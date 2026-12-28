import { api, watchTest, type Config } from "./index";
export type Settings = { instructions: string; model: string };
export type Mode = "published" | "draft" | "compare";
export type Plan = {
  generation: number;
  release: string;
  identity: {
    profiles?: import("./index").Profiles | null;
    build?: string;
    pin?: { release_id?: string };
  };
  settings: Settings;
  models: string[];
  history: number;
  tools: string[];
  provider?: string;
  scenario?: {
    first: string;
    follow_up: string;
    instruction: string;
    tool: string;
  };
};
export type Branch = {
  id: string;
  side: string;
  settings: Settings;
  status: string;
  answer?: string;
  reason?: string;
  usage?: unknown;
  ms?: number;
  tools: string[];
  before: unknown;
  after: unknown;
  spans?: { name: string; start: number; duration: number }[];
  events: { stage: string; ms?: number }[];
};
export type Submission = {
  text: string;
  mode: Mode;
  revision: number;
  event: string;
  external: boolean;
  draft?: Settings;
  retry?: string;
};
// Older threads can contain draft/comparison data. A new message never reuses it.
export function conversationRequest(
  text: string,
  revision: number,
  retry?: string,
): Submission {
  return {
    text,
    revision,
    event: crypto.randomUUID(),
    mode: "published",
    external: true,
    retry,
  };
}

export type Turn = {
  started: number;
  request: Submission;
  prefix: [string, string][];
  status: string;
  branches: Branch[];
};
export type Thread = { id: string; expires: number; turns: Turn[]; plan: Plan };
export type Library = {
  items: { id: string; title?: string; count: number; expires: number }[];
  edit: boolean;
  external: boolean;
  plan: Plan;
  max_turns: number;
  max_threads: number;
  retention: number;
};
export const agentTests = <T>(config: Config) =>
  api<T>({ action: "agent-tests", config });
export async function published<T>(
  kind: "playground" | "message-action",
  body: Config,
) {
  const { proof } = await agentTests<{ proof: string }>({
    op: "live",
    kind,
    body,
  });
  return api<T>({ action: kind, config: body, ticket: proof });
}
export type Frame = {
  sequence: number;
  snapshot: Thread;
  done: boolean;
  gap: boolean;
};
export async function readEvents(
  stream: ReadableStream<Uint8Array>,
  receive: (f: Frame) => void,
  signal: AbortSignal,
) {
  const reader = stream.getReader(),
    decoder = new TextDecoder();
  const stop = () => void reader.cancel().catch(() => {});
  signal.addEventListener("abort", stop, { once: true });
  let buffer = "";
  try {
    while (!signal.aborted) {
      const part = await reader.read();
      if (part.done) break;
      buffer += decoder.decode(part.value, { stream: true });
      if (buffer.length > 8388608) throw Error("Test response too large");
      const frames = buffer.split(/\r?\n\r?\n/);
      buffer = frames.pop()!;
      for (const frame of frames) {
        const data = frame
          .split(/\r?\n/)
          .find((line) => line.startsWith("data:"));
        if (data && !signal.aborted) receive(JSON.parse(data.slice(5)));
      }
    }
  } finally {
    signal.removeEventListener("abort", stop);
    stop();
  }
}
export class AccessLost extends Error {}
export async function observe(
  agent: string,
  thread: string,
  event: string,
  signal: AbortSignal,
  receive: (t: Thread) => void,
  open: (request: {
    data: Config;
    signal: AbortSignal;
  }) => Promise<Response> = watchTest,
) {
  let cursor = 0,
    done = false;
  for (let attempt = 0; attempt < 3 && !signal.aborted && !done; attempt++) {
    try {
      const response = await open({
        data: { agent, thread, event, cursor },
        signal,
      });
      if ([401, 403, 404].includes(response.status))
        throw new AccessLost(
          "Test access ended or this thread expired. Sign in again to check access.",
        );
      if (!response.ok || !response.body)
        throw Error("Test stream unavailable");
      await readEvents(
        response.body,
        (f) => {
          if (
            f.snapshot.id !== thread ||
            f.snapshot.turns.at(-1)?.request.event !== event
          )
            return;
          if (!done && f.sequence > cursor) {
            cursor = f.sequence;
            receive(f.snapshot);
            done = f.done;
          }
        },
        signal,
      );
    } catch (error) {
      if (signal.aborted) return;
      if (error instanceof AccessLost) throw error;
    }
    if (!done) await new Promise((r) => setTimeout(r, 400));
  }
  if (!done && !signal.aborted)
    throw Error(
      "Updates paused. Reconnect to view progress without sending again.",
    );
}
