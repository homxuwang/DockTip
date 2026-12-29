import AppKit

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var statusItem: NSStatusItem!
    private var overlay: DockOverlayController!

    func applicationDidFinishLaunching(_ notification: Notification) {
        overlay = DockOverlayController()
        overlay.start()

        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        statusItem.button?.title = "🐱"

        let menu = NSMenu()
        menu.addItem(withTitle: "巡逻散步", action: #selector(doPatrol), keyEquivalent: "")
        menu.addItem(withTitle: "蜷缩睡觉", action: #selector(doSleep), keyEquivalent: "")
        menu.addItem(withTitle: "玩耍", action: #selector(doPlay), keyEquivalent: "")
        menu.addItem(.separator())
        menu.addItem(withTitle: "退出 DockTip", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        statusItem.menu = menu
    }

    @objc private func doPatrol() { overlay.brain.commandPatrol(rail: DockRail.detect()) }
    @objc private func doSleep() { overlay.brain.commandSleep() }
    @objc private func doPlay() { overlay.brain.commandPlay() }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
