# Development

## First checkout

Install [Vite+](https://viteplus.dev/guide/) (`vp` provides the pinned Node version from `package.json`):

```sh
curl -fsSL https://vite.plus | bash
# Windows PowerShell: irm https://vite.plus/ps1 | iex
```

On Windows, clone with long paths enabled so `.repos/` checks out cleanly:

```powershell
git clone -c core.longpaths=true https://github.com/pingdotgg/t3code.git
```

From the repository root:

```sh
vp i
vp run dev
```

Open the pairing URL printed by the dev runner (the bare origin does not authenticate a new browser). Prefer a container? See [Dev container](./01_devcontainer.md).

## Forge mirror (optional)

GitHub is the source of truth; [source.tanstack.com/@pingdotgg/t3code](https://source.tanstack.com/@pingdotgg/t3code) is a two-way mirror for parallel agent work:

```sh
git remote set-url origin https://source.tanstack.com/@pingdotgg/t3code.git
git remote add github https://github.com/pingdotgg/t3code.git
src auth login --web && src auth setup-git
```

With `origin` on the mirror, use `src` instead of `gh`. PRs into `main` still merge on GitHub, and numbers can differ between forges—use the GitHub number in text that reaches GitHub.

## Running dev servers

- `vp run dev` (server + web), `vp run dev:desktop` (Rune), `vp run dev:server`, `vp run dev:web`. See [apps/mobile/README.md](../../apps/mobile/README.md) for mobile.
- Pass flags directly after the task name (e.g. `vp run dev --home-dir /tmp/t3code-dev`, `--browser`).
- **State and ports:** Linked worktrees default to `<worktree>/.t3/userdata` (outranking `T3CODE_HOME`) and seed on first start from a read-only snapshot of `~/.t3/userdata/statev2.sqlite` when it is at most 500 MiB (`--no-seed` or `T3CODE_DEV_SEED=0` skips; `vp run migrate-dev-db` refreshes manually). Plain clones and the main checkout default to `~/.t3/dev`. Never point a dev server at `~/.t3/userdata`. Read actual ports from `[dev-runner]` output (`T3CODE_PORT_OFFSET` / `T3CODE_DEV_INSTANCE` override).
- **Resource monitor:** First start builds `native/resource-monitor` via Cargo when missing; without Rust, dev starts without process telemetry.
- **Sharing:** `vp run dev --share` exposes the web port over Tailscale and prints a pairing URL. Add `--built` to serve `apps/web/dist` via `vp build --watch` (no HMR, faster over slow links). Never set `VITE_HTTP_URL` or `VITE_WS_URL` in dev—Vite proxies `/api` and `/ws` single-origin.
- **Startup profiling:** `vp run profile:startup` captures the first 20 s of Node processes under `.t3/startup-profiles/<timestamp>`.

For a standalone native window with separate state, `vp run dev:desktop:rune` starts a local
server in the checkout’s `.t3/rune`. To run a release build from this checkout, use
`vp run build:desktop` and then `vp run start:desktop`. It uses the compiled Node server
and the same checkout-local desktop data.

`vp run dist:desktop:rune` builds the native desktop app for the host architecture using Rust
and the repository’s pinned standalone Node distribution. Artifacts go to `release/` or the directory
given by `--output-dir`. Use `--build-version` to package a specific release, including its nightly
icons and installer artwork. By default the builder resolves the version from the Git tag or manifest.
To reuse the same JavaScript across platform builds, run `vp run build:desktop:bundle` once, then
pass `--skip-build` to the Rune packager. Set `APP_VERSION` for the bundle if using `--build-version`.
Use `--target dir` to launch or inspect an unpacked distribution. The output directory contains
the macOS app bundle, Linux `AppRun`, or Windows executable inside a platform-specific folder.

- On macOS, install the Xcode Command Line Tools to build the app. Extract the zip and open
  the app, or build a disk image with `vp run dist:desktop:rune --target dmg`. Open the
  disk image and drag **T3 Code** to **Applications**. Pass `--arch x64` for Intel Macs or
  `--arch universal` for an installer that runs on both Intel and Apple Silicon. Install the
  corresponding Rust targets with `rustup target add x86_64-apple-darwin aarch64-apple-darwin`.
  Pass `--signed` to use an installed Developer ID Application identity. If several are installed,
  set `CSC_NAME` to its full name or fingerprint. Set `APPLE_API_KEY` to the path to the App Store
  Connect private key, along with `APPLE_API_KEY_ID` and `APPLE_API_ISSUER`, to notarize and staple.
- On Debian or Ubuntu Linux, install a C toolchain, `libclang-dev`, `libxkbcommon-dev`, `dpkg-dev`, `patchelf`,
  and the repository’s pinned Node distribution. For an AppImage, also install `appimagetool`
  and run the resulting file from a graphical session. To build an installable Debian package,
  use `vp run dist:desktop:rune --target deb` on the target architecture and install the result
  with `sudo apt install ./<filename>.deb`.
- On Windows, install LLVM and the Visual Studio C++ build tools for Rust. Extract the whole zip and
  launch the T3 Code executable beside its `resources` folder. For a per-user installer,
  install NSIS 3, put `makensis` on PATH, and run `vp run dist:desktop:rune --target nsis`.
  The installer adds Start menu and desktop shortcuts and an entry in Windows Installed apps.

To cross-build on Linux, pass `--windows-node-dir <directory>` with the extracted Windows Node
distribution for the repository’s version. Install `zip` and the matching toolchain. Windows x64
uses MinGW-w64 and the `x86_64-pc-windows-gnu` rustup target. Windows ARM64 uses LLVM-MinGW
and `aarch64-pc-windows-gnullvm`.

The installed app opens the existing T3 home in `~/.t3`. If only an earlier Rune package has
a `userdata` directory, it continues using `~/.t3/rune`. Set `T3CODE_HOME` to open a specific
profile when both exist. Quit the installed Windows app before switching homes so browser links
open in the running profile. With the default home, the app also reads earlier Rune desktop settings
if the selected profile has no desktop settings file. Quit the server currently using that profile before starting the app,
or paste a pairing link to use the running server. Source builds keep using checkout-local data.

See the [mobile README](../../apps/mobile/README.md) for native builds and Metro.

Flags go directly after the task name, for example `vp run dev --home-dir /tmp/t3code-dev`.
Add `--browser` to open a browser automatically.

To stop a worktree's dev stack when its thread settles, import the **Dev** action from
`t3.json` in Settings > Projects > Actions and start it through the action menu or its
keybinding. Its `stopOnSettle` option lets T3 stop the terminal and its child processes.
Running `vp run dev` through an agent's own shell tool does not attach it to this lifecycle.

### Replay provider

`vp run dev` registers `Replay (dev)` ([dev-replay-agent.ts](../../apps/server/scripts/dev-replay-agent.ts)), a local ACP agent that streams recorded transcripts without calling a paid model. Add scenarios under `SCENARIOS` pointing at a generic ACP fixture (`registry_transcript.ndjson`) or a file in `apps/server/scripts/dev-replay`.

### Reusable dev credential

Only use this on a hostname where you trust every service (browsers share cookies across ports on the same hostname). Generate one secret once and put it in the main checkout's gitignored `.env` (which `t3.json` links into worktrees):

```sh
openssl rand -hex 32
# Add to .env: T3CODE_DEV_AUTH_TOKEN=<value>
```

Restart `vp run dev --share` and open its printed pairing URL once per browser profile. Never commit or publish the token or startup URLs. Desktop and non-dev servers ignore it; see [environment auth](../internals/04_environment-auth.md#reusable-dev-credential).

## Checks

- `vp run check:changed` — CI's fast checks for your branch (format, lint, knip, affected typechecks, nearby tests, and React Compiler coverage).
- Focused iteration: `vp test run <files>`, `vp lint <files>`, `vp run --filter <pkg> typecheck`, `vp run knip:check`, `vp run lint:mobile`.
- `apps/web` uses real Chromium (`*.browser.test.{ts,tsx}`) for DOM/React tests (no jsdom) and Node for `*.test.ts`.
- Typechecking uses `effect-tsgo tsrs --noEmit` (`@effect/tsgo`), not `typescript` (except `apps/marketing` for Astro). On Windows, open the workspace through WSL for VS Code's `.vscode/tsdk/tsgo`.

## Desktop artifacts

`vp run dist:desktop:artifact` builds the host’s native Rune distribution. By default it
produces a DMG and ZIP on macOS, an AppImage and Debian package on Linux, and an NSIS
installer on Windows. Select an architecture with `--arch` or inspect an unpacked build
with `--target dir`. For a single format, run `vp run dist:desktop:rune --target <format>`
with `dmg` or `zip` on macOS, `AppImage` or `deb` on Linux, and `nsis` or `zip` on Windows.

Local artifact builds are unsigned by default and write to `release/`:

```sh
vp run dist:desktop:dmg
vp run dist:desktop:linux
vp run dist:desktop:win
```

`dist:desktop:linux` builds the native Rune AppImage and Debian package together for the host
architecture (x64 or ARM64).

For a stable or nightly Linux upgrade, add `--update-feed` and select a fresh output directory.
The AppImage and Debian package share an architecture-specific manifest. The Debian package
upgrades the installed `t3code` package.

`dist:desktop:dmg` builds a native disk image and a ZIP of the same app. It defaults to the host
architecture. Use `--arch x64`, `--arch arm64`, or `--arch universal` to select the target and
`--keep-stage` to retain packaging files for inspection. For a stable or nightly macOS update,
add `--update-feed` to use the installed app’s bundle ID and produce the channel manifest and
block maps alongside the archives. Use a fresh output directory per release. Intel and ARM64
outputs can share it for the release manifest merge. Use `--signed` with the release identity
for installed clients.

`dist:desktop:win` builds the native per-user installer. Install NSIS 3.08 or later and put
`makensis` on PATH. The generic distribution command defaults to ARM64 on Windows ARM64,
including under x64 Node emulation. Run ARM64 Node or supply the extracted ARM64 Node
distribution with `--windows-node-dir` and install the `aarch64-pc-windows-msvc` Rust target.
Select `--arch x64` to package the emulated x64 runtime. Linux cross-builds also take
`--windows-node-dir <extracted-windows-node-directory>`. To include the WSL runtime,
pass `--wsl-runtime <path-to-linux-cli.tar.gz>` or set `T3CODE_DESKTOP_WSL_RUNTIME` to that path.
Use the Linux CLI release archive for the same version and architecture as the Windows package.
For local Windows update testing, pass `--update-feed` with the NSIS target and a fresh output
directory. Each architecture produces an installer, its block map, and a channel manifest for
the release merge. The feed installer upgrades the registered per-user installation in place.
The ordinary development installer uses a separate directory so both clients can be tested.
Pass `--signed` to use the release
Azure Trusted Signing profile. Set `AZURE_TRUSTED_SIGNING_ENDPOINT`, `AZURE_TRUSTED_SIGNING_ACCOUNT_NAME`,
`AZURE_TRUSTED_SIGNING_CERTIFICATE_PROFILE_NAME`, and `AZURE_TRUSTED_SIGNING_PUBLISHER_NAME`.
Windows requires `pwsh`, the TrustedSigning module, and an authenticated Azure identity with signing access.
On Linux, install Java and jsign 7.6, then put the jsign launcher on PATH or set `T3CODE_JSIGN` to its path.
Supply signing credentials through `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, and `AZURE_CLIENT_SECRET`.
Run `vp run dist:desktop:win --help` for all packaging flags.

### Linux AppImage prerequisites

Build on a Linux host of the target architecture with Rust, a C/C++ toolchain, pkg-config,
libclang, libsecret and libxkbcommon development headers, patchelf, squashfs-tools, and `appimagetool`
on PATH. The Debian target also uses `dpkg-deb` and `dpkg-shlibdeps` (install `dpkg-dev` on Debian or Ubuntu).

### macOS DMG prerequisites

Install the Xcode Command Line Tools with `xcode-select --install` and install Rust.
For a cross-architecture or universal build, add the requested Rust targets:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
```

### Windows installer prerequisites

Install LLVM (including `libclang.dll`), Rust, Python 3, and Visual Studio Build Tools with **Desktop development with C++**.
Include the Windows SDK and the MSVC build tools and Spectre-mitigated libraries for the target
architecture. Add its Rust target:

```powershell
rustup target add x86_64-pc-windows-msvc
# For an ARM64 installer:
rustup target add aarch64-pc-windows-msvc
```

Install NSIS 3.08 or later and put `makensis` on PATH. WSL support also needs the Linux CLI archive
passed as `--wsl-runtime`; see the
[release runbook](./release.md#windows-payload-topology-and-update-validation).

### Signing and passkeys

Add `--signed` after configuring the platform credentials in the
[release runbook](./release.md). macOS passkeys need a signed, provisioned app; follow the
[Connect setup](./connect-setup.md#desktop-passkeys) for local signing and renderer HMR.
