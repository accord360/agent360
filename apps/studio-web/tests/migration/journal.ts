import { type DatabaseSync } from "node:sqlite";
import {
  closeSync,
  fsyncSync,
  fchmodSync,
  readFileSync,
  linkSync,
  mkdirSync,
  openSync,
  renameSync,
  unlinkSync,
  writeFileSync,
  lstatSync,
  realpathSync,
} from "node:fs";
import { dirname, resolve } from "node:path";
import { check, read } from "./checkout.ts";
import type { Comparison } from "../../src/api/checkout.ts";

type Entry = {
  file: string;
  before: string | null;
  after: string | null;
  tmp: string;
  backup: string;
  inode?: number;
};
function names(base: string, e: Entry) {
  const path = resolve(base, e.file);
  check(
    path.startsWith(base + "/") &&
      realpathSync.native(dirname(path)) === dirname(path),
  );
  return { path, tmp: path + e.tmp, backup: path + e.backup };
}
function exists(p: string) {
  return !!lstatSync(p, { throwIfNoEntry: false });
}
function remove(p: string) {
  if (exists(p)) unlinkSync(p);
}
function flush(dir: string) {
  const fd = openSync(dir, "r");
  try {
    fsyncSync(fd);
  } finally {
    closeSync(fd);
  }
}
// The only automatic rollback candidates are our own unchanged outputs.
// A competing edit leaves both it and the backup intact for manual recovery.
export function recover(db: DatabaseSync, base: string, scope: string) {
  const row = db.prepare("SELECT * FROM recovery WHERE slot=1").get();
  if (!row) return;
  check(row.scope === scope, 409);
  const entries: Entry[] = JSON.parse(String(row.entries));
  let conflict = false;
  for (const e of entries.reverse()) {
    try {
      const { path, tmp, backup } = names(base, e);
      if (!row.done) {
        if (
          exists(tmp) &&
          exists(path) &&
          lstatSync(tmp).ino === lstatSync(path).ino
        )
          remove(tmp);
        if (
          exists(backup) ||
          (e.before === null && exists(path) && lstatSync(path).ino === e.inode)
        ) {
          const current = read(base, e.file);
          if (current !== null) {
            check(current === e.after && lstatSync(path).ino === e.inode, 409);
            unlinkSync(path);
          }
          if (exists(backup)) renameSync(backup, path);
        }
      }
      remove(tmp);
      remove(backup);
      flush(dirname(path));
    } catch {
      // Still restore the other files. Keep the journal for manual reconciliation.
      conflict = true;
    }
  }
  check(!conflict, 409);
  db.exec("DELETE FROM recovery");
}

export function replaceFiles(
  db: DatabaseSync,
  base: string,
  scope: string,
  prefix: string,
  diff: Comparison[],
  afterFile = () => {},
) {
  const entries: Entry[] = diff.map((f) => {
    const suffix = ".studio-" + crypto.randomUUID();
    return {
      file: f.path.slice(prefix.length),
      before: f.text,
      after: f.next,
      tmp: suffix,
      backup: suffix + ".old",
    };
  });
  // Git omits the empty triggers directory in a new SDK project. Only
  // materialize this known directory on confirmed apply, never on preview.
  if (
    entries.some(
      (e) =>
        e.before === null &&
        /^src\/agent360_src\/triggers\/[a-z][a-z0-9_]*\.rs$/.test(e.file),
    )
  ) {
    const parent = resolve(base, "src/agent360_src");
    const triggers = resolve(parent, "triggers");
    check(realpathSync.native(parent) === parent);
    if (!exists(triggers)) mkdirSync(triggers);
  }
  db.prepare("INSERT INTO recovery VALUES(1,?,?,0)").run(
    scope,
    JSON.stringify(entries),
  );
  try {
    for (const e of entries) {
      const { path, tmp } = names(base, e);
      check(read(base, e.file) === e.before, 409);
      if (e.after !== null) {
        const fd = openSync(
          tmp,
          "wx",
          e.before === null ? 0o600 : lstatSync(path).mode & 0o777,
        );
        try {
          writeFileSync(fd, e.after);
          if (e.before !== null) fchmodSync(fd, lstatSync(path).mode & 0o777);
          fsyncSync(fd);
          e.inode = lstatSync(tmp).ino;
        } finally {
          closeSync(fd);
        }
      }
    }
    db.prepare("UPDATE recovery SET entries=?").run(JSON.stringify(entries));
    for (const e of entries) {
      const { path, tmp, backup } = names(base, e);
      check(read(base, e.file) === e.before, 409);
      if (e.before !== null) {
        renameSync(path, backup);
        check(readBackup(backup) === e.before, 409);
      }
      if (e.after !== null) {
        linkSync(tmp, path); // fail if another editor created the destination
        unlinkSync(tmp);
      }
      flush(dirname(path));
      afterFile();
    }
    db.exec("UPDATE recovery SET done=1");
  } finally {
    recover(db, base, scope);
  }
}
function readBackup(path: string) {
  check(realpathSync.native(path) === path && lstatSync(path).nlink === 1);
  return readFileSync(path, "utf8");
}
