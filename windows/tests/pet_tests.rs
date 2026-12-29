use docktip::effects::{draw_effects, draw_yarn_ball, PixelBuffer};
use docktip::pet_brain::{PetBrain, PetState};
use docktip::pose::{Act, EyeMode};
use docktip::rig::Rig;
use docktip::style::{Style, BUILTINS};
use docktip::taskbar::TaskbarRail;
use docktip::toys::Plaything;

#[test]
fn taskbar_rail_handles_standard_and_autohide() {
    // Standard 1080p with 48px bottom taskbar
    let rail = TaskbarRail::from_rects(0, 1920, 1080, 1032, Some(1032), 1.0, false);
    assert_eq!(rail.ground_y, 1032.0);
    assert!(rail.left > 0.0 && rail.right < 1920.0);
    assert_eq!(rail.clamp_x(-50.0), rail.left);
    assert_eq!(rail.clamp_x(5000.0), rail.right);

    // Auto-hide taskbar falls back cleanly to monitor/work bottom
    let auto_hide = TaskbarRail::from_rects(0, 2560, 1440, 1440, None, 1.5, false);
    assert_eq!(auto_hide.ground_y, 1440.0);
    assert_eq!(auto_hide.dpi_scale, 1.5);
}

#[test]
fn patrol_stays_on_taskbar_and_transitions() {
    let rail = TaskbarRail::default_1080p();
    let mut brain = PetBrain::new(&rail, 12345);
    assert_eq!(brain.state, PetState::Patrol);

    let mut saw_non_patrol = false;
    for _ in 0..900 {
        brain.step(1.0 / 60.0, &rail, Some((1000.0, 960.0)));
        assert!(brain.x >= rail.left - 0.01 && brain.x <= rail.right + 0.01);
        if brain.state != PetState::Patrol {
            saw_non_patrol = true;
        }
    }
    assert!(saw_non_patrol, "Pet should autonomously transition from Patrol to another state");
}

#[test]
fn sleep_closes_eyes_draws_zzz_and_wakes_on_click() {
    let rail = TaskbarRail::default_1080p();
    let mut brain = PetBrain::new(&rail, 777);
    brain.command_sleep();
    for _ in 0..120 {
        brain.step(1.0 / 60.0, &rail, None);
    }
    assert_eq!(brain.state, PetState::Sleep);
    assert_eq!(brain.anim.eyes(), EyeMode::Closed);

    // Verify Zzz effect renders visible pixels
    let style = Style::by_id("marmalade");
    let frame = Rig::build(brain.anim.pose, style, brain.anim.heading, brain.anim.eyes(), brain.anim.time, 1.0);
    let mut pixels = vec![0u8; 240 * 220 * 4];
    let mut pb = PixelBuffer { w: 240, h: 220, pixels: &mut pixels };
    draw_effects(&mut pb, &brain.anim, &frame, style, 1.0, 0.0, 0.0);
    let non_zero_alpha = pixels.iter().skip(3).step_by(4).filter(|&&a| a > 10).count();
    assert!(non_zero_alpha > 20, "Sleep Zzz overlay should render visible pixels");

    // Clicking sleeping cat wakes it up with a stretch
    brain.on_click();
    assert_eq!(brain.state, PetState::Wake);
    assert_eq!(brain.anim.act, Act::Wake);
}

#[test]
fn play_toys_and_interactive_yarn_chase() {
    let rail = TaskbarRail::default_1080p();
    let mut brain = PetBrain::new(&rail, 999);

    for toy in Plaything::ALL {
        brain.command_play(Some(toy));
        for _ in 0..60 {
            brain.step(1.0 / 60.0, &rail, None);
        }
        assert_eq!(brain.state, PetState::Play);
        assert!(brain.anim.toy_show > 0.5);
    }

    // Toss interactive yarn ball and verify cat chases & bats it
    brain.command_toss_yarn(&rail);
    assert!(brain.yarn.active);
    assert_eq!(brain.state, PetState::ChaseYarn);
    let start_x = brain.x;
    for _ in 0..180 {
        brain.step(1.0 / 60.0, &rail, None);
        assert!(brain.yarn.x >= rail.left && brain.yarn.x <= rail.right);
        assert!(brain.yarn.y_above >= 0.0);
    }
    assert!((brain.x - start_x).abs() > 10.0, "Cat should run towards the tossed yarn");

    // Verify yarn ball rasterizer produces opaque pixels
    let mut ypix = vec![0u8; 64 * 64 * 4];
    let mut ypb = PixelBuffer { w: 64, h: 64, pixels: &mut ypix };
    draw_yarn_ball(&mut ypb, 0.5, 0xF08C2E, 1.0);
    let opaque = ypix.iter().skip(3).step_by(4).filter(|&&a| a > 200).count();
    assert!(opaque > 200, "Yarn ball should render solid pixels");
}

#[test]
fn all_builtin_coats_build_valid_shader_rigs() {
    let rail = TaskbarRail::default_1080p();
    let mut brain = PetBrain::new(&rail, 2026);
    brain.step(0.016, &rail, None);

    for style in BUILTINS {
        let frame = Rig::build(brain.anim.pose, style, brain.anim.heading, brain.anim.eyes(), brain.anim.time, 1.0);
        assert!(!frame.prims.is_empty());
        assert!(
            frame.prims.len() <= 100,
            "Coat {} exceeded HLSL Prim[100] buffer limit: {}",
            style.id,
            frame.prims.len()
        );
        for p in &frame.prims {
            assert!(p.a.x.is_finite() && p.a.y.is_finite() && p.b.x.is_finite() && p.b.y.is_finite());
        }
    }
}

#[test]
fn pixel_buffer_alpha_bounds_crops_tightly() {
    let mut pix = vec![0u8; 64 * 64 * 4];
    let mut pb = PixelBuffer { w: 64, h: 64, pixels: &mut pix };
    assert_eq!(pb.alpha_bounds(), None);

    pb.fill_circle(30.0, 22.0, 8.0, (240, 140, 46), 1.0);
    let (x0, y0, cw, ch) = pb.alpha_bounds().expect("circle should have tight bounds");
    assert!(x0 >= 20 && y0 >= 12);
    assert!(cw <= 22 && ch <= 22);
}

#[test]
fn config_round_trip_saves_and_loads() {
    use docktip::config::AppConfig;
    let dir = std::env::temp_dir().join("docktip_test_cfg");
    let path = dir.join("preferences.txt");
    let cfg = AppConfig {
        style_id: "calico".into(),
        size_scale: 0.78,
        sounds: false,
        frame_cache: true,
        autostart: true,
    };
    cfg.save_to(&path).expect("save config");
    let loaded = AppConfig::load_from(&path);
    assert_eq!(loaded, cfg);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sound_bank_synthesizes_valid_wav_headers() {
    use docktip::sounds::{SoundBank, SoundKind};
    let bank = SoundBank::new(true);
    for kind in [SoundKind::Meow, SoundKind::Purr, SoundKind::Tap] {
        let wav = bank.wav_bytes(kind);
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }
}

#[test]
fn frame_cache_rle_round_trip_and_disk_reload() {
    use docktip::frame_cache::{decode_rle, encode_rle, CachedFrame, FrameCache, FrameKey};
    let mut bgra = vec![0u8; 16 * 12 * 4];
    // Paint a few opaque pixels in the middle
    for i in 20..36 {
        bgra[i * 4] = 46;
        bgra[i * 4 + 1] = 140;
        bgra[i * 4 + 2] = 240;
        bgra[i * 4 + 3] = 255;
    }
    let frame = CachedFrame { x0: 10, y0: 14, w: 16, h: 12, bgra };
    let encoded = encode_rle(&frame);
    assert!(encoded.len() < frame.bytes(), "RLE should compress sparse sprite frame");
    let decoded = decode_rle(&encoded).expect("RLE decode");
    assert_eq!(decoded, frame);

    let dir = std::env::temp_dir().join("docktip_test_fcache");
    let _ = std::fs::remove_dir_all(&dir);
    let key = FrameKey {
        style_idx: 0,
        act_code: 1,
        toy_code: 0,
        dir_bucket: 4,
        frame_bucket: 7,
        scale_q: 62,
    };
    {
        let mut cache = FrameCache::new(true, Some(dir.clone()));
        cache.put(key, frame.clone());
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(key), Some(&frame));
    }
    // Reload from disk in a fresh FrameCache instance
    {
        let mut cache2 = FrameCache::new(true, Some(dir.clone()));
        assert_eq!(cache2.len(), 0);
        assert_eq!(cache2.get(key), Some(&frame));
        assert_eq!(cache2.len(), 1);
    }
    let _ = std::fs::remove_dir_all(&dir);
}


