import AppKit

/// Walkable horizontal rail along the top edge of the macOS Dock (in screen points, y up).
struct DockRail {
    let left: CGFloat
    let right: CGFloat
    let groundY: CGFloat

    var width: CGFloat { max(1, right - left) }

    func clampX(_ x: CGFloat) -> CGFloat {
        min(max(x, left), right)
    }

    static func detect() -> DockRail {
        guard let screen = NSScreen.main ?? NSScreen.screens.first else {
            return DockRail(left: 120, right: 1320, groundY: 64)
        }
        let full = screen.frame
        let visible = screen.visibleFrame
        let dockHeight = max(0, visible.minY - full.minY)
        let pad: CGFloat = 72
        let left = full.minX + pad
        let right = max(left + 40, full.maxX - pad)
        let groundY = dockHeight > 0 ? visible.minY : full.minY + 4
        return DockRail(left: left, right: right, groundY: groundY)
    }
}
