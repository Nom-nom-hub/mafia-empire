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
          const commands = {
            dashboard: { cli: "dashboard", needsRequest: false },
            new_game: { cli: "new-game", needsRequest: true },
            acknowledge_celebration: { cli: "acknowledge-celebration", needsRequest: true },
            create_world: { cli: "create-world", needsRequest: true },
            jobs: { cli: "jobs", needsRequest: false },
            start_job: { cli: "start-job", needsRequest: true },
            businesses: { cli: "businesses", needsRequest: false },
            collect_income: { cli: "collect-income", needsRequest: true },
            buy_campaign_perk: { cli: "buy-campaign-perk", needsRequest: true },
            buy_business: { cli: "buy-business", needsRequest: true },
            staff_business: { cli: "staff-business", needsRequest: true },
            upgrade_business: { cli: "upgrade-business", needsRequest: true },
            sell_business: { cli: "sell-business", needsRequest: true },
            close_business: { cli: "close-business", needsRequest: true },
            crew: { cli: "crew", needsRequest: false },
            hire_helper: { cli: "hire-helper", needsRequest: true },
            train_skill: { cli: "train-skill", needsRequest: true },
            train_helper: { cli: "train-helper", needsRequest: true },
            assign_helper: { cli: "assign-helper", needsRequest: true },
            dismiss_helper: { cli: "dismiss-helper", needsRequest: true },
            properties: { cli: "properties", needsRequest: false },
            buy_property: { cli: "buy-property", needsRequest: true },
            sell_property: { cli: "sell-property", needsRequest: true },
            lease_property: { cli: "lease-property", needsRequest: true },
            end_property_lease: { cli: "end-property-lease", needsRequest: true },
            claim_district: { cli: "claim-district", needsRequest: true },
            district_detail: { cli: "district-detail", needsRequest: true },
            guard_district: { cli: "guard-district", needsRequest: true },
            hire_guard: { cli: "hire-guard", needsRequest: true },
            dismiss_guard: { cli: "dismiss-guard", needsRequest: true },
            press_rival: { cli: "press-rival", needsRequest: true },
            declare_war: { cli: "declare-war", needsRequest: true },
            attack_district: { cli: "attack-district", needsRequest: true },
            offer_truce: { cli: "offer-truce", needsRequest: true },
            demand_tribute: { cli: "demand-tribute", needsRequest: true },
            bribe_official: { cli: "bribe-official", needsRequest: true },
            lay_low: { cli: "lay-low", needsRequest: true },
            hire_lawyer: { cli: "hire-lawyer", needsRequest: true },
            jail_lawyer: { cli: "jail-lawyer", needsRequest: true },
            pay_fixer: { cli: "pay-fixer", needsRequest: true },
            order_crew: { cli: "order-crew", needsRequest: true },
            serve_jail_day: { cli: "serve-jail-day", needsRequest: true },
          };
          const entry = commands[payload.command];
          const command = entry ? entry.cli : null;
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
          if (entry.needsRequest) {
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
