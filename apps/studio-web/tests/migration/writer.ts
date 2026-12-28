import { triggerPlan, validateSource } from "./plan.ts";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  check,
  hash,
  inspect,
  safe,
  select,
  type Binding,
  type Caller,
  Rejected,
} from "./checkout.ts";
import { recover, replaceFiles } from "./journal.ts";
import type {
  TriggerPlan,
  LocalResult,
  Patch,
  Proposal,
  SourceFile,
  Comparison,
} from "../../src/api/checkout.ts";

type Request = {
  action: string;
  key: string;
  ticket?: string;
  config?: {
    base?: string;
    revision?: string;
    edits?: Patch[];
    operation?: TriggerPlan;
    creation?: import("../../src/api/creation.ts").Creation;
  };
};
const operations = [
  "git-status",
  "git-open",
  "git-save",
  "git-review",
  "git-apply",
  "git-discard",
];
function compare(files: SourceFile[], edits: Patch[]): Comparison[] {
  check(
    Array.isArray(edits) &&
      edits.length &&
      edits.length <= 16 &&
      new Set(edits.map((e) => e.id)).size === edits.length,
  );
  const diff = edits.map(({ id, next }) => {
    const f = files.find((item) => item.id === id);
    check(f, 409);
    if (next !== null) {
      safe(next);
      if (f.path.endsWith(".md"))
        check(next.trim().length && next.length <= 32768);
      if (f.path.endsWith(".json")) {
        const value = JSON.parse(next);
        check(value && typeof value === "object" && !Array.isArray(value));
        safe(JSON.stringify(value));
      }
      if (
        f.text?.includes("\r\n") &&
        !f.text.replaceAll("\r\n", "").includes("\n")
      )
        next = next.replace(/\r?\n/g, "\r\n");
    }
    check(next !== f.text, 409);
    return {
      ...f,
      next,
      kind: next === null ? "removed" : f.text === null ? "added" : "modified",
    };
  });
  for (const added of diff.filter((f) => f.kind === "added")) {
    const removed = diff.find(
      (f) => f.kind === "removed" && f.text === added.next,
    );
    if (removed) {
      removed.kind = "renamed from";
      added.kind = "renamed to";
    }
  }
  return diff;
}
export function database(path: string, schema: string) {
  const db = new DatabaseSync(path);
  db.exec(readFileSync(schema, "utf8"));
  db.exec(
    "PRAGMA synchronous=FULL; PRAGMA secure_delete=ON; CREATE TABLE IF NOT EXISTS recovery(slot INTEGER PRIMARY KEY,scope TEXT,entries TEXT,done INTEGER); CREATE TABLE IF NOT EXISTS drafts(id TEXT PRIMARY KEY, payload TEXT NOT NULL)",
  );
  return db;
}

export class Writer {
  db: DatabaseSync;
  bindings: Binding[];
  tickets = new Map<string, { signature: string; until: number }>();
  constructor(db: DatabaseSync, bindings: Binding[]) {
    this.db = db;
    this.bindings = bindings;
  }
  private issue(signature: string) {
    for (const [id, p] of this.tickets)
      if (p.until < Date.now()) this.tickets.delete(id);
    check(this.tickets.size < 512, 429);
    const id = crypto.randomUUID();
    this.tickets.set(id, { signature, until: Date.now() + 120000 });
    return id;
  }
  private consume(ticket: string | undefined, signature: string) {
    const plan = this.tickets.get(ticket ?? "");
    this.tickets.delete(ticket ?? "");
    check(plan?.signature === signature && plan.until >= Date.now(), 409);
  }
  execute(c: Caller, request: Request) {
    const { action, key, ticket, config } = request;
    const db = this.db;
    const actor = hash(c.actor);
    const tenant = hash([c.tenant, c.environment, c.project, c.application]);
    let scope = tenant,
      object = "";
    function audit(outcome: string) {
      db.prepare("INSERT INTO agent360_source_audit VALUES(?,?,?,?,?,?,?)").run(
        crypto.randomUUID(),
        scope,
        actor,
        operations.includes(action) ? action : "invalid",
        object,
        outcome,
        Date.now(),
      );
    }
    try {
      check(operations.includes(action));
      const b = select(this.bindings, c);
      scope = hash([tenant, b.root, b.repository, b.directory]);
      const basePath = resolve(b.root, b.directory);
      recover(db, basePath, scope);
      const source = inspect(b, c);
      const { context } = source;
      object = context.commit;
      if (action === "git-status") return context;
      if (key === "studio/create") {
        check(
          (action === "git-review" || action === "git-apply") &&
            config?.creation &&
            !config.edits &&
            !config.operation,
        );
        check(context.identity === config.base, 409);
        const { targets, edits } = source.creation(config.creation);
        const diff = compare(targets, edits);
        const signature = hash([
          scope,
          actor,
          c.session,
          key,
          source.stamp,
          config.creation,
          diff,
        ]);
        if (action === "git-review") {
          const id = this.issue(signature);
          audit("reviewed");
          return {
            context,
            base: context.identity,
            files: targets,
            diff,
            ticket: id,
          };
        }
        this.consume(ticket, signature);
        audit("applying");
        replaceFiles(db, basePath, scope, source.prefix, diff);
        audit("applied");
        return { saved: true };
      }
      check(typeof key === "string" && Object.hasOwn(context.paths, key));
      const files = source.files(key);
      const base = hash([source.stamp, files]);
      const result: LocalResult = { context, base, files };
      // A branch switch invalidates review. Keep the previous branch's draft in its own slot.
      const slot = hash([scope, actor, key, context.branch]);
      const row = db.prepare("SELECT payload FROM drafts WHERE id=?").get(slot);
      const draft: Proposal | undefined = row
        ? JSON.parse(String(row.payload))
        : undefined;
      const registry = !!c.sources && key === "registration/triggers";
      function planned(operation: TriggerPlan) {
        check(registry && c.sources);
        if (operation.action === "create" || operation.action === "update")
          check(
            operation.workflow &&
              Object.hasOwn(context.paths, "workflow/" + operation.workflow),
          );
        return triggerPlan(c.sources, files, operation, source.newTrigger);
      }
      if (draft && action !== "git-discard") {
        let stale = false;
        if (draft.operation && action !== "git-save") {
          const initial = files.length;
          try {
            const expected = planned(draft.operation);
            check(hash(expected) === hash(draft.edits), 409);
          } catch (e) {
            files.length = initial;
            if (action !== "git-open") throw e;
            stale = true;
          }
        }
        for (const edit of draft.edits) {
          check(
            (registry && (action === "git-save" || stale)) ||
              files.some((f) => f.id === edit.id),
            409,
          );
          if (edit.next !== null) safe(edit.next);
        }
        // Keep the current checkout base so a conflicted draft can still
        // be discarded or explicitly saved against a new base.
        result.draft = stale ? { ...draft, base: "stale" } : draft;
      }
      if (action === "git-open") {
        audit("opened");
        return result;
      }
      check(context.writable && !context.blocked?.[key]);
      check(config?.base === base && config.revision === draft?.revision, 409);
      function update(state: string, proposal?: Proposal) {
        db.exec("BEGIN IMMEDIATE");
        try {
          if (proposal)
            db.prepare("INSERT OR REPLACE INTO drafts VALUES(?,?)").run(
              slot,
              JSON.stringify(proposal),
            );
          else db.prepare("DELETE FROM drafts WHERE id=?").run(slot);
          db.prepare(
            "INSERT OR REPLACE INTO agent360_source_reviews VALUES(?,?,?,?,?,?,?,?,?)",
          ).run(
            scope,
            actor,
            slot,
            proposal?.revision ?? draft?.revision ?? "",
            context.commit,
            base,
            context.target,
            state,
            Date.now(),
          );
          audit(state);
          db.exec("COMMIT");
        } catch (e) {
          db.exec("ROLLBACK");
          throw e;
        }
      }
      if (action === "git-discard") {
        update("discarded");
        return { context, base, files };
      }
      if (action === "git-save") {
        check(
          registry
            ? config.operation && !config.edits?.length
            : !config.operation && config.edits,
        );
        const patches = config.operation
          ? planned(config.operation)
          : config.edits!;
        if (c.sources && !registry)
          validateSource(c.sources, key, files, patches, context.pairs?.[key]);
        const edits = compare(files, patches).map(({ id, next }) => ({
          id,
          next,
        }));
        const saved = {
          base,
          operation: config.operation,
          revision: crypto.randomUUID(),
          edits,
        };
        update("draft", saved);
        return { ...result, draft: saved };
      }
      check(draft && draft.base === base, 409);
      check(registry === !!draft.operation, 409);
      if (c.sources && !registry)
        validateSource(
          c.sources,
          key,
          files,
          draft.edits,
          context.pairs?.[key],
        );
      const diff = compare(files, draft.edits);
      const signature = hash([actor, scope, c.session, base, draft, diff]);
      if (action === "git-review") {
        const id = this.issue(signature);
        update("reviewed", draft);
        return { ...result, diff, ticket: id };
      }
      this.consume(ticket, signature);
      update("applying", draft);
      replaceFiles(db, basePath, scope, source.prefix, diff);
      update("applied");
      return { saved: true };
    } catch (e) {
      const code = e instanceof Rejected ? e.status : 403;
      audit(code === 409 ? "conflict" : "denied");
      throw new Rejected(code);
    }
  }
}
