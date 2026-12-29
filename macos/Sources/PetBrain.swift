import Foundation

enum PetState: String {
    case patrol, idle, sit, sleep, wake, play, purr, meow
}

/// Autonomous Dock pet state machine (Swift counterpart to windows/src/pet_brain.rs).
final class PetBrain {
    private(set) var state: PetState = .patrol
    private(set) var x: CGFloat
    private(set) var targetX: CGFloat
    private(set) var facingRight: Bool = true
    private(set) var stateTimer: Double = 0
    private(set) var stateDuration: Double = 7.0

    init(rail: DockRail) {
        self.x = rail.left + rail.width * 0.35
        self.targetX = rail.clampX(self.x + 240)
    }

    func commandPatrol(rail: DockRail) {
        pickTarget(rail: rail)
        enter(.patrol, duration: Double.random(in: 6...11))
    }

    func commandSleep() {
        enter(.sleep, duration: Double.random(in: 20...40))
    }

    func commandPlay() {
        enter(.play, duration: Double.random(in: 10...16))
    }

    func onClick() {
        if state == .sleep {
            enter(.wake, duration: 0.95)
        } else {
            enter(Bool.random() ? .purr : .meow, duration: 1.8)
        }
    }

    func step(dt: Double, rail: DockRail) {
        let dt = min(max(dt, 0.001), 0.05)
        stateTimer += dt
        x = rail.clampX(x)

        switch state {
        case .patrol:
            let dx = targetX - x
            if abs(dx) < 10 || stateTimer >= stateDuration {
                chooseNext(rail: rail)
            } else {
                let dir: CGFloat = dx >= 0 ? 1 : -1
                facingRight = dir >= 0
                x = rail.clampX(x + dir * 72 * CGFloat(dt))
            }
        default:
            if stateTimer >= stateDuration {
                chooseNext(rail: rail)
            }
        }
    }

    private func enter(_ next: PetState, duration: Double) {
        state = next
        stateTimer = 0
        stateDuration = duration
    }

    private func pickTarget(rail: DockRail) {
        let dir: CGFloat = (x - rail.left < 140) ? 1 : (rail.right - x < 140 ? -1 : (Bool.random() ? 1 : -1))
        let dist = CGFloat.random(in: 140...max(180, rail.width * 0.4))
        targetX = rail.clampX(x + dir * dist)
    }

    private func chooseNext(rail: DockRail) {
        switch state {
        case .patrol:
            let r = Double.random(in: 0..<1)
            if r < 0.35 { enter(.sit, duration: Double.random(in: 5...9)) }
            else if r < 0.65 { enter(.play, duration: Double.random(in: 8...14)) }
            else if r < 0.85 { enter(.idle, duration: Double.random(in: 2...4)) }
            else { enter(.sleep, duration: Double.random(in: 16...32)) }
        case .sleep:
            enter(.wake, duration: 0.95)
        default:
            pickTarget(rail: rail)
            enter(.patrol, duration: Double.random(in: 5...10))
        }
    }
}
