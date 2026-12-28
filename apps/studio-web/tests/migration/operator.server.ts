// Server-side client for the trusted operator transport. The caller owns credentials.
export type Cursor = { application: string; run: string; sequence: number };
export type Command =
  | { kind: "inspect" }
  | { kind: "observe"; after?: Cursor }
  | { kind: "cancel"; key: string };
type Transition = { sequence: number; status: string; step: string };
export type OperatorReply = {
  version: 1;
  run: string;
  status: string;
  observation:
    | null
    | ({ cursor: Cursor; status: string } & (
        | { kind: "history_gap"; earliest: number }
        | {
            kind: "committed";
            events: Transition[];
            has_more: boolean;
            transient: string[];
          }
      ));
};
export async function operator(
  send: (body: {
    version: 1;
    run: string;
    command: Command;
  }) => Promise<Response>,
  run: string,
  command: Command,
): Promise<OperatorReply> {
  const response = await send({ version: 1, run, command });
  const json = await response.json().catch(() => null);
  if (!response.ok)
    throw Error(
      ["denied", "conflict", "invalid", "version", "unavailable"].includes(json)
        ? json
        : "unavailable",
    );
  if (
    json?.version !== 1 ||
    json.run !== run ||
    typeof json.status !== "string"
  )
    throw Error("invalid");
  if (
    command.kind === "observe" &&
    (!["committed", "history_gap"].includes(json.observation?.kind) ||
      json.observation.cursor?.run !== run)
  )
    throw Error("invalid");
  return json;
}
