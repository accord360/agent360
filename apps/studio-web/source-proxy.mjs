#!/usr/bin/env node
// Private pipe to the development connector. No token or repository mounted here.
import { connect } from "node:net";
const socket = connect("/source-ipc/source.sock");
socket.on("error", () => {
  process.exitCode = 1;
});
socket.setTimeout(26500, () => socket.destroy(new Error("Source timeout")));
process.stdin.pipe(socket).pipe(process.stdout);
