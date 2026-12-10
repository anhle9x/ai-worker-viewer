import Cocoa
import FlutterMacOS

@main
class AppDelegate: FlutterAppDelegate {
    /// AI Worker Viewer: `--mcp` (the stdio bridge an AI client on the admin's computer starts, one per
    /// session) is handled before NSApplicationMain. Once NSApplication starts, macOS checks the process in
    /// as a running copy of the app; with a few of those and no window, opening the Viewer from Finder or
    /// the AI Worker menu bar app activates one of them and shows "is not open anymore" instead of a window.
    /// aiworkerviewer_core_main runs the bridge and exits the process itself.
    /// AI Worker Viewer: `--mcp` (cầu stdio mà công cụ AI trên máy quản trị mở, mỗi phiên một bản) được xử lý
    /// trước NSApplicationMain. NSApplication đã chạy thì macOS ghi tiến trình là một bản app đang mở; có vài bản
    /// như vậy mà không có cửa sổ thì mở Viewer từ Finder hay app thanh menu AI Worker sẽ kích hoạt một bản đó và
    /// báo "is not open anymore" thay vì hiện cửa sổ. aiworkerviewer_core_main chạy cầu rồi tự thoát tiến trình.
    static func main() {
        if CommandLine.arguments.dropFirst().first == "--mcp" {
            _ = aiworkerviewer_core_main()
            exit(0)
        }
        _ = NSApplicationMain(CommandLine.argc, CommandLine.unsafeArgv)
    }

    var launched = false;
  override func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
      dummy_method_to_enforce_bundling()
    // https://github.com/leanflutter/window_manager/issues/214
    return false
  }
    
    override func applicationShouldOpenUntitledFile(_ sender: NSApplication) -> Bool {
        if (launched) {
            handle_applicationShouldOpenUntitledFile();
        }
        return true
    }
    
    override func applicationDidFinishLaunching(_ aNotification: Notification) {
        launched = true;
        NSApplication.shared.activate(ignoringOtherApps: true);
    }
}
