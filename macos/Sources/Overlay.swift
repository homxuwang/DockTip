import AppKit

/// Transparent floating NSPanel perched along the macOS Dock top edge.
/// Ready to host the Metal SDF cat renderer (mirroring brocketdesign/cat-cursor Sources/Renderer.swift).
final class DockOverlayController {
    private let panel: NSPanel
    private var rail = DockRail.detect()
    let brain: PetBrain
    private var timer: Timer?

    init() {
        self.brain = PetBrain(rail: rail)
        let rect = NSRect(x: brain.x - 72, y: rail.groundY, width: 144, height: 132)
        panel = NSPanel(
            contentRect: rect,
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        panel.ignoresMouseEvents = false
    }

    func start() {
        panel.orderFrontRegardless()
        timer = Timer.scheduledTimer(withTimeInterval: 1.0 / 60.0, repeats: true) { [weak self] _ in
            self?.tick(dt: 1.0 / 60.0)
        }
    }

    func stop() {
        timer?.invalidate()
        timer = nil
        panel.orderOut(nil)
    }

    private func tick(dt: Double) {
        rail = DockRail.detect()
        brain.step(dt: dt, rail: rail)
        panel.setFrameOrigin(NSPoint(x: brain.x - 72, y: rail.groundY))
    }
}
