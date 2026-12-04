# AI Worker Viewer

AI Worker Viewer is the remote support app of [AI Worker](https://github.com/anhle9x/ai-worker).
It is a modified version of [RustDesk](https://github.com/rustdesk/rustdesk) 1.5.3 and is not
affiliated with or endorsed by the RustDesk project or Purslane Tech Pte. Ltd.

## License

Like RustDesk, this fork is licensed under the GNU Affero General Public License v3.0
(see [LICENCE](LICENCE)). The original copyright notices are kept.

## Changes from RustDesk 1.5.3

- App name `AIWorkerViewer` (shown as "AI Worker Viewer"), set in the
  [ai-worker-viewer-common](https://github.com/anhle9x/ai-worker-viewer-common) fork of
  `hbb_common`. Being a custom name, it skips RustDesk's update check and opens
  `aiworkerviewer://` links instead of `rustdesk://`.
- AI Worker icons in `res/` and `flutter/`.
- Windows product name and description.
- `.github/workflows/ai-worker-viewer.yml` builds the Windows x64 exe and msi, unsigned.

No server address or key is built in: the AI Worker installer writes them into the
configuration on each machine.
