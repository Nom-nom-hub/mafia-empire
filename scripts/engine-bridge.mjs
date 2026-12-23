/* global process */
// Dev-only engine bridge for the browser preview.
//
// POST /__engine with { command, request? } runs the real `me-simctl` binary
// against out/dev-world and returns its JSON. Nothing is faked: the browser
// preview reads and writes the same SQLite world as the desktop app.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";

export function engineBridge() {
  return {
    name: "mafia-engine-bridge",
    apply: "serve",
    configureServer(server) {
      const root = process.cwd();
      const dataDir = path.join(root, "out", "dev-world");

      const fail = (res, status, message) => {
        res.statusCode = status;
        res.setHeader("Content-Type", "text/plain; charset=utf-8");
        res.setHeader("Cache-Control", "no-store");
        res.end(message);
      };

      server.middlewares.use("/__engine", (req, res) => {
        if (req.method !== "POST") {
          fail(res, 405, "Use POST for engine calls.");
          return;
        }
        let body = "";
        req.on("data", (chunk) => {
          body += chunk.toString();
        });
        req.on("end", () => {
          let payload;
          try {
            payload = JSON.parse(body);
          } catch {
            fail(res, 400, "The request body is not valid JSON.");
            return;
          }
          const command =
            payload.command === "dashboard"
              ? "dashboard"
              : payload.command === "create_world"
                ? "create-world"
                : null;
          if (!command) {
            fail(res, 400, "Unknown engine command.");
            return;
          }
          const exe = process.platform === "win32" ? "me-simctl.exe" : "me-simctl";
          const binary = path.join(root, "target", "debug", exe);
          if (!existsSync(binary)) {
            fail(res, 503, "The game engine binary is not built. Run `cargo build -p me-app` and reload.");
            return;
          }
          const args = ["ipc", command, "--data-dir", dataDir];
          if (command === "create-world") {
            args.push("--request", JSON.stringify(payload.request ?? {}));
          }
          const child = spawn(binary, args, { cwd: root });
          let stdout = "";
          let stderr = "";
          child.stdout.on("data", (chunk) => {
            stdout += chunk.toString();
          });
          child.stderr.on("data", (chunk) => {
            stderr += chunk.toString();
          });
          child.on("error", (error) => {
            fail(res, 500, `The game engine could not start: ${error.message}`);
          });
          child.on("close", (code) => {
            if (code === 0) {
              res.statusCode = 200;
              res.setHeader("Content-Type", "application/json; charset=utf-8");
              res.setHeader("Cache-Control", "no-store");
              res.end(stdout);
            } else {
              fail(res, 500, stderr.trim() || "The game engine command failed.");
            }
          });
        });
      });
    },
  };
}
