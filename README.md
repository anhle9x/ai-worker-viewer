[Tiếng Việt](README.vi.md) | English <!-- i18n-allow -->

# AI Worker Viewer

The remote support app of [AI Worker](https://github.com/anhle9x/ai-worker): an admin sees and controls a staff computer to help, and only after the person at that computer clicks **Accept**.

AI Worker Viewer is a modified version of [RustDesk](https://github.com/rustdesk/rustdesk) 1.5.3. It is not affiliated with or endorsed by the RustDesk project or Purslane Tech Pte. Ltd.

## How it works

- **Your own server.** Computers find each other through your own RustDesk server (`hbbs` and `hbbr`), started with a required key. Nothing goes through RustDesk's public servers.
- **Staff say yes each time.** The app is set to ask the person at the computer before every session (`approve-mode = 'click'`), with a one-time password.
- **Admins connect with the same app.** Type the staff computer's ID, or open `aiworkerviewer://connection/new/<ID>`. A **Control** button on the AI Worker admin page that opens this link is planned, not released yet.
- **No server address is built in.** The AI Worker installer writes the server address and key into each computer's configuration, so this repository holds no company details.

## Download

Builds are on the [Releases](https://github.com/anhle9x/ai-worker-viewer/releases) page, with a `SHA256SUMS` file. Only Windows x64 is built so far (`.exe` and `.msi`), and the files are not code-signed yet, so Windows SmartScreen may warn before the first run.

## Configuration

The app reads `AIWorkerViewer2.toml`:

| System | Folder |
|---|---|
| Windows, installed as a service | `C:\Windows\ServiceProfiles\LocalService\AppData\Roaming\AIWorkerViewer\config\` |
| Windows, not installed | `%APPDATA%\AIWorkerViewer\config\` |
| macOS | `~/Library/Preferences/io.github.anhle9x.AIWorkerViewer/` |

```toml
rendezvous_server = 'board.example.com:21116'

[options]
custom-rendezvous-server = 'board.example.com'
relay-server = 'board.example.com'
key = '<public key of your hbbs, id_ed25519.pub>'
approve-mode = 'click'
verification-method = 'use-temporary-password'
```

Replace `board.example.com` with your server. The server needs ports 21115–21117/tcp and 21116/udp open to the networks of your staff and admins.

## Changes from RustDesk 1.5.3

- App name `AIWorkerViewer`, shown as "AI Worker Viewer", set in the [ai-worker-viewer-common](https://github.com/anhle9x/ai-worker-viewer-common) fork of `hbb_common`. The name has no spaces because Windows service and `taskkill` commands use it unquoted. With a name other than RustDesk the app skips RustDesk's update check and opens `aiworkerviewer://` links instead of `rustdesk://`.
- Identifiers `io.github.anhle9x` (organization) and `io.github.anhle9x.aiworkerviewer` (bundle id and Android package) instead of `com.carriez`.
- AI Worker icons, and the Windows product name and description.
- [`.github/workflows/ai-worker-viewer.yml`](.github/workflows/ai-worker-viewer.yml) builds the Windows x64 `.exe` and `.msi`, unsigned. Run it by hand, or push a tag `viewer-<version>` to publish a pre-release. The upstream workflows are kept in the tree but switched off.

## Build

Run the **AI Worker Viewer (Windows x64)** workflow from the Actions tab. To build on your own machine, follow RustDesk's [build guide](https://rustdesk.com/docs/en/dev/build/) with this repository and `git clone --recurse-submodules`.

## License

GNU Affero General Public License v3.0, like RustDesk: see [LICENCE](LICENCE). The original copyright notices are kept. AI Worker itself stays under the MIT licence; it only ships the built files of this app, as a separate program.
