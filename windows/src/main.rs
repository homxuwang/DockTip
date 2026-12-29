#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use docktip::pet_brain::{PetBrain, PetState};
use docktip::rig::Rig;
use docktip::style::Style;
use docktip::taskbar::TaskbarRail;
use docktip::toys::Plaything;

fn run_logic_self_test() -> Result<(), String> {
    let rail = TaskbarRail::default_1080p();
    let mut brain = PetBrain::new(&rail, 2026);
    let style = Style::by_id("marmalade");

    // 1. Patrol stays inside taskbar bounds
    for _ in 0..180 {
        brain.step(1.0 / 60.0, &rail, Some((900.0, 950.0)));
        if brain.x < rail.left - 0.1 || brain.x > rail.right + 0.1 {
            return Err(format!("Cat walked outside taskbar rail: x={}", brain.x));
        }
    }

    // 2. Sleep transitions to closed eyes & builds valid rig
    brain.command_sleep();
    for _ in 0..90 {
        brain.step(1.0 / 60.0, &rail, None);
    }
    if brain.state != PetState::Sleep {
        return Err("Expected Sleep state".into());
    }
    let frame = Rig::build(brain.anim.pose, style, brain.anim.heading, brain.anim.eyes(), brain.anim.time, 1.0);
    if frame.prims.is_empty() || frame.prims.len() > 100 {
        return Err(format!("Unexpected primitive count: {}", frame.prims.len()));
    }

    // 3. Clicking sleeping cat wakes it up
    brain.on_click();
    if brain.state != PetState::Wake {
        return Err(format!("Expected Wake after click, got {:?}", brain.state));
    }

    // 4. Playing with toys & tossing yarn
    brain.command_play(Some(Plaything::Feather));
    for _ in 0..60 {
        brain.step(1.0 / 60.0, &rail, None);
    }
    if brain.anim.toy_show < 0.5 {
        return Err("Toy did not fade in during Play".into());
    }

    brain.command_toss_yarn(&rail);
    if !brain.yarn.active || brain.state != PetState::ChaseYarn {
        return Err("Yarn toss did not trigger ChaseYarn".into());
    }
    for _ in 0..240 {
        brain.step(1.0 / 60.0, &rail, None);
    }

    println!("DockTip logic self-test passed ({} prims).", frame.prims.len());
    Ok(())
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--logictest") {
        if let Err(e) = run_logic_self_test() {
            eprintln!("Self-test failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    unsafe {
        // Enable PerMonitorV2 DPI awareness for crisp rendering on 125%/150%/200% displays
        docktip::win32::SetProcessDpiAwarenessContext(docktip::win32::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Single-instance guard
        let name = docktip::win32::wide("Local\\DockTip.DesktopPet");
        let mutex = docktip::win32::CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if docktip::win32::GetLastError() == docktip::win32::ERROR_ALREADY_EXISTS {
            if !mutex.is_null() {
                docktip::win32::CloseHandle(mutex);
            }
            return;
        }

        if let Err(e) = docktip::overlay::run_overlay() {
            eprintln!("DockTip error: {e}");
        }

        if !mutex.is_null() {
            docktip::win32::CloseHandle(mutex);
        }
    }
}

#[cfg(not(windows))]
fn main() {
    if let Err(e) = run_logic_self_test() {
        eprintln!("Self-test failed: {e}");
        std::process::exit(1);
    }
}
