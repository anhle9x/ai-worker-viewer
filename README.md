[Tiếng Việt](README.vi.md) | English <!-- i18n-allow -->

# AI Worker Viewer

The remote support app of [AI Worker](https://github.com/anhle9x/ai-worker): an admin sees and controls a staff computer to help, and only after the person at that computer clicks **Accept**.

AI Worker Viewer is a modified version of [RustDesk](https://github.com/rustdesk/rustdesk) 1.5.3. It is not affiliated with or endorsed by the RustDesk project or Purslane Tech Pte. Ltd.

## How it works

- **Your own server.** Computers find each other through an ID server and a relay that you run on your AI Worker board's server (`aiwv-id` and `aiwv-relay`, started with a required key). Nothing goes through a public server. AI Worker sets both up with one command: `sudo bash server/viewer-server.sh <board name>`, see [Remote support with AI Worker Viewer](https://github.com/anhle9x/ai-worker/blob/main/docs/INSTALL.md#remote-support-with-ai-worker-viewer-optional).
- **Two editions of the same app.** A staff computer can only be controlled: every outgoing connection is refused, and the person accepts each session with a click, with no password. An admin's computer can only control others. The AI Worker installers decide which, in a file only the computer's administrator can write.
- **Admins connect from the AI Worker Admin page.** Each staff computer that sent its Viewer ID has a **Control** button under **Computers and their keys**; it opens `aiworkerviewer://connection/new/<ID>`. Typing the ID in the app works too.
- **No server address is built in.** The installers write the server address and key on each computer, so this repository holds no company details.

## Download

Builds are on the [Releases](https://github.com/anhle9x/ai-worker-viewer/releases) page, with a `SHA256SUMS` file: Windows x64 (`.exe`) and macOS on Apple silicon (`.dmg`). The files are not code-signed yet, so Windows SmartScreen or macOS may warn before the first run. Most teams never download them by hand: the AI Worker installers carry the build that `packaging/viewer-lock.json` pins and check it by SHA-256.

## Configuration

The app reads `ai-worker-viewer.json`:

| System | File |
|---|---|
| Windows | next to the installed program, `C:\Program Files\AIWorkerViewer\ai-worker-viewer.json` |
| macOS | `/Library/Application Support/AIWorkerViewer/ai-worker-viewer.json` |
| Linux | `/etc/ai-worker-viewer/ai-worker-viewer.json` |

```json
{"role": "staff", "server": "board.example.com", "key": "<public key of your ID server, id_ed25519.pub>"}
```

`role` is `staff` or `admin`; a missing or broken file counts as `staff`. Replace `board.example.com` with your server. The server needs ports 21115–21117/tcp and 21116/udp open to the networks of your staff and admins.

## Changes from RustDesk 1.5.3

- App name `AIWorkerViewer`, shown as "AI Worker Viewer", set in the [ai-worker-viewer-common](https://github.com/anhle9x/ai-worker-viewer-common) fork of `hbb_common`. The name has no spaces because Windows service and `taskkill` commands use it unquoted. With a name other than RustDesk the app skips RustDesk's update check and opens `aiworkerviewer://` links instead of `rustdesk://`. The shipped program, its core library and its Windows helpers carry the AI Worker Viewer name.
- Identifiers `io.github.anhle9x` (organization) and `io.github.anhle9x.aiworkerviewer` (bundle id and Android package) instead of `com.carriez`.
- The staff and admin editions above (`src/ai_worker_role.rs`). The staff edition shows only its ID and a tip to click Accept: no Settings, About or one-time password. The admin edition is titled Admin, keeps Connect, Transfer file, View camera and Terminal in its connect menus, has no Discovered tab, and runs a small MCP server so AI tools on the admin's computer can see a session (`src/mcp.rs`).
- Only English and Vietnamese in the Language menu. No tray icon of its own, and no calls to a web API server, which AI Worker does not run.
- AI Worker icons, and the Windows product name and description.
- [`.github/workflows/ai-worker-viewer.yml`](.github/workflows/ai-worker-viewer.yml) builds the Windows x64 `.exe` and `.msi` and a macOS `.dmg` (Intel by default, Apple silicon on request), unsigned, as artifacts of the run. It runs only by hand. Before packing, it fails when the original name could reach a user's computer: a file or folder name, a text file such as Info.plist or a table of the `.msi`, or a string in a program that is not on the list of internal names in [`.github/ai-worker/names-allow.txt`](.github/ai-worker/names-allow.txt) ([`check-names.py`](.github/ai-worker/check-names.py)). The upstream workflows are kept in the tree but switched off, and the upstream files are left as they are, so updates from RustDesk merge cleanly.

## Build

Run the **AI Worker Viewer** workflow from the Actions tab. To build on your own machine, follow RustDesk's [build guide](https://rustdesk.com/docs/en/dev/build/) with this repository and `git clone --recurse-submodules`.

## Releases

Each release is a pre-release tagged `aw-<upstream version>-<n>`, for example `aw-1.5.3-5`, published by hand:

1. Run the **AI Worker Viewer** workflow on the commit and take the files from its artifacts. When GitHub's Apple silicon Macs are busy, build the Mac app on a Mac from the same commit instead.
2. Publish the pre-release on that commit with the `.exe`, the `.dmg` and one `SHA256SUMS` for them: `gh release create aw-1.5.3-6 --prerelease --target <commit> <files>`. Say in its notes where each file was built.
3. In AI Worker, pin it in `packaging/viewer-lock.json` (the tag, each file's name and SHA-256): the installers take only that build.

## License

GNU Affero General Public License v3.0, like RustDesk: see [LICENCE](LICENCE). The original copyright notices are kept. AI Worker itself stays under the MIT licence; it only ships the built files of this app, as a separate program.
