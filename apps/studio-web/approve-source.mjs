#!/usr/bin/env node
// Run as the local Studio owner, only for a request visible in your own browser.
import { statSync, writeFileSync } from "node:fs";
import { join, isAbsolute } from "node:path";
const dir = process.env.AGENT360_SOURCE_APPROVAL_DIR;
const id = process.argv[2] ?? "";
if (!dir || !isAbsolute(dir) || !/^[A-Za-z0-9_-]{43}$/.test(id))
  throw Error(
    "Expected the request ID shown by Studio and a configured approval directory.",
  );
const info = statSync(dir);
if (
  !info.isDirectory() ||
  info.uid !== process.getuid() ||
  (info.mode & 0o077) !== 0
)
  throw Error("The approval directory must be private to the Studio user.");
writeFileSync(join(dir, id), "", { flag: "wx", mode: 0o600 });
console.log("Local request approved. Continue in Studio.");
