# Repository and Environment Audit — Stage 1

Date: 2026-12-23
Auditor: lead engineer (Buffy)

## 1. Repository state

**The repository is empty of project content.** Before this stage it held no
files except the Git worktree pointer.

| Check | Result |
| --- | --- |
| Working folder | `/workspace/chats/64bdee34621d4f3e6d41c430` |
| Git repository | Present. The folder holds a `.git` file that points to a linked worktree |
| Branch | `freebuff/64bdee34621d4f3e6d41c430` |
| Existing history | Two empty import commits (`Initial cloud project`, `Import cloud project files`) |
| Existing source, docs, config, tests | None |
| Existing design assets or reference image | None |
| Existing build scripts or CI | None |

Conclusion: this is a greenfield project. There is no old code to preserve and
no legacy constraint to respect.

## 2. Environment and tools

The workspace is a Linux cloud VM, not a Windows machine. The game targets
Windows 10 and 11.

| Tool | Status | Version / note |
| --- | --- | --- |
| OS | Present | Ubuntu 24.04.5 LTS, x86_64, kernel 7.0.0 |
| User | Non-root | uid 105735555 |
| Free disk | OK | about 7.8 GB free on `/workspace` |
| Git | Present | 2.43.0 |
| Node.js | Present | v24.22.1 |
| npm | Present | 11.19.1 |
| pnpm / yarn | Absent | Use npm |
| Python | Present | 3.12.3 |
| C / C++ toolchain | Present | `gcc`, `cc`, `make`, `pkg-config` |
| curl, wget | Present | Network probes work |
| **Rust (`rustc`, `cargo`, `rustup`)** | **Absent** | Must be installed in the next stage (rustup download endpoint is reachable) |
| **Tauri CLI** | **Absent** | Installed with the Rust toolchain in Phase 0 |
| **WebKitGTK 4.1** | **Absent** | Needed to build or run a Tauri window on Linux |
| **Windows / WebView2 / MSVC** | **Absent** | Windows builds, installers and Windows desktop tests cannot run here |
| SQLite CLI | Absent | Not required: the app embeds SQLite through `rusqlite` (bundled) |
| GitHub CLI | Absent | Not required for local work |

### Network reachability (probed on 2026-12-23)

| Endpoint | Result |
| --- | --- |
| `registry.npmjs.org` | HTTP 200 |
| `static.rust-lang.org` (rustup) | HTTP 200 |
| `index.crates.io` | HTTP 200 |
| `github.com` | HTTP 200 |

The package registries are reachable, so Rust and npm dependencies can be
installed later. `crates.io` rejected the plain HTML probe with HTTP 403, but
the index and static download endpoints that Cargo uses answered.

## 3. What this environment cannot do

Be direct about this. The following cannot be verified in this VM:

1. **Any Windows build.** The MSI/NSIS installer, the portable build, the
   WebView2 runtime and Windows 10/11 behavior need a Windows machine.
2. **A Tauri window.** A Tauri 2 app on Linux needs WebKitGTK 4.1 and GTK
   development packages. They are absent and the user is not root. A Linux
   window is not a substitute for the Windows target in any case.
3. **Desktop end-to-end tests with real app instances.** These need Windows
   (or at least a Linux desktop session). Phase 0 must set up a real Windows
   runner: Teck's Windows PC or a Windows CI job (free for public repositories).
4. **Hole punching across real NATs.** Loopback and LAN tests run anywhere.
   Real NAT traversal needs two machines on different networks. Small public
   test worlds need volunteer machines.
5. **Code signing.** No certificate is purchased or planned. Releases are
   unsigned and Windows SmartScreen will warn on first run. This is stated in
   the release notes, not hidden.

## 4. What this environment can do

- Git, Node, npm, Python and a C toolchain work today. Front-end typechecks,
  builds and unit tests (Vitest) can run here.
- Rust can be installed with rustup. All Rust crates that do not open a window
  (`me-core`, `me-content`, `me-sim`, `me-store`, `me-app`, `me-net`) are
  platform-neutral and can be compiled and tested here, including two-process
  network tests over loopback UDP.
- Windows packaging and the real desktop end-to-end tests run on a Windows
  machine or Windows CI job. The architecture keeps those steps thin and
  scripted so that Linux work and Windows verification stay in step.

## 5. Consequences for the plan

1. Phase 0 must install the Rust toolchain and verify that a headless Rust
   workspace builds and tests in this VM, and that the Windows packaging path
   works on a Windows runner.
2. The authoritative game engine is written as platform-neutral Rust libraries.
   The Tauri shell is a thin layer. This lets most logic be tested in this VM
   and keeps Windows-only risk in packaging and windowing.
3. Every phase must end in something runnable. Where the runnable check needs
   Windows, the phase acceptance check names the Windows runner explicitly.
4. No test result is claimed until it was run. Nothing was built in Stage 1.

## 6. What Stage 1 delivered

Documentation and repository hygiene only:

- `README.md`, `AGENTS.md`, `.gitignore`, `.editorconfig`
- `docs/AUDIT.md`, `docs/ARCHITECTURE.md`, `docs/GAME_DESIGN_DOCUMENT.md`,
  `docs/ECONOMY_DESIGN.md`, `docs/NETWORKING.md`, `docs/SECURITY.md`,
  `docs/DATABASE_SCHEMA.md`, `docs/UI_DESIGN_SYSTEM.md`, `docs/TESTING.md`,
  `docs/ROADMAP.md`, `docs/RISK_REGISTER.md`,
  `docs/IMPLEMENTATION_CHECKLIST.md`, `docs/DESIGN_REFERENCE.md`

No source code, no build configuration, no dependencies, no tests. The files
are in the working tree on the chat branch and are not committed.
