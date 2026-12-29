use crate::maths::V4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Pattern {
    Solid = 0,
    Tabby = 1,
    Tuxedo = 2,
    Patches = 3,
    Points = 4,
    Spots = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Accessory {
    None = 0,
    Collar = 1,
    Bow = 2,
    Santa = 3,
}

/// Built-in cat coat preset, adapted from brocketdesign/cat-cursor.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub id: &'static str,
    pub name: &'static str,
    pub english_name: &'static str,
    pub pattern: Pattern,
    pub fur: u32,
    pub fur2: u32,
    pub eye: u32,
    pub pupil: u32,
    pub pupil_size: f32,
    pub eye_size: f32,
    pub outline: u32,
    pub outline_width: f32,
    pub inner: u32,
    pub nose: bool,
    pub accent: u32,
    pub accessory: Accessory,
    pub accessory_color: u32,
    pub chub: f32,
    pub head: f32,
    pub ears: f32,
    pub tail: f32,
    pub fluff: f32,
    pub says: &'static str,
}

pub const BUILTINS: &[Style] = &[
    Style {
        id: "marmalade",
        name: "大橘",
        english_name: "Marmalade",
        pattern: Pattern::Tabby,
        fur: 0xF08C2E,
        fur2: 0xB9531A,
        eye: 0xFFFFFF,
        pupil: 0x1A1210,
        pupil_size: 0.84,
        eye_size: 1.0,
        outline: 0xFAFAF7,
        outline_width: 1.0,
        inner: 0xF6B07A,
        nose: false,
        accent: 0xF08C2E,
        accessory: Accessory::None,
        accessory_color: 0xD8392F,
        chub: 1.06,
        head: 1.0,
        ears: 1.0,
        tail: 1.0,
        fluff: 1.0,
        says: "MEOW!",
    },
    Style {
        id: "midnight",
        name: "小黑",
        english_name: "Midnight",
        pattern: Pattern::Solid,
        fur: 0x0A0A0C,
        fur2: 0x2A2A2A,
        eye: 0xE5B437,
        pupil: 0x050505,
        pupil_size: 0.68,
        eye_size: 1.0,
        outline: 0xFAFAF7,
        outline_width: 1.0,
        inner: 0x1E1E22,
        nose: false,
        accent: 0xE5B437,
        accessory: Accessory::None,
        accessory_color: 0xD8392F,
        chub: 1.0,
        head: 1.0,
        ears: 1.0,
        tail: 1.0,
        fluff: 1.0,
        says: "MEOW!",
    },
    Style {
        id: "tuxedo",
        name: "奶牛猫",
        english_name: "Tuxedo",
        pattern: Pattern::Tuxedo,
        fur: 0x17181C,
        fur2: 0xFBFAF6,
        eye: 0x8CCB5E,
        pupil: 0x0B0B0B,
        pupil_size: 0.70,
        eye_size: 1.0,
        outline: 0xD9DCE3,
        outline_width: 1.0,
        inner: 0xE9A7A7,
        nose: true,
        accent: 0x8CCB5E,
        accessory: Accessory::Bow,
        accessory_color: 0xD8392F,
        chub: 1.0,
        head: 1.0,
        ears: 1.0,
        tail: 1.0,
        fluff: 1.0,
        says: "MEOW!",
    },
    Style {
        id: "calico",
        name: "三花",
        english_name: "Calico",
        pattern: Pattern::Patches,
        fur: 0xFBF5EA,
        fur2: 0xE58A3A,
        eye: 0x5B9E6B,
        pupil: 0x171310,
        pupil_size: 0.74,
        eye_size: 1.0,
        outline: 0xC9BBA6,
        outline_width: 1.0,
        inner: 0xF2B6AC,
        nose: true,
        accent: 0xE58A3A,
        accessory: Accessory::None,
        accessory_color: 0xD8392F,
        chub: 1.0,
        head: 1.0,
        ears: 1.0,
        tail: 1.0,
        fluff: 1.0,
        says: "MEW!",
    },
    Style {
        id: "siamese",
        name: "暹罗",
        english_name: "Siamese",
        pattern: Pattern::Points,
        fur: 0xEFE2CC,
        fur2: 0x4A382F,
        eye: 0x6FB6E8,
        pupil: 0x14202B,
        pupil_size: 0.62,
        eye_size: 1.0,
        outline: 0xFAFAF7,
        outline_width: 1.0,
        inner: 0x6B5145,
        nose: false,
        accent: 0x6FB6E8,
        accessory: Accessory::None,
        accessory_color: 0xD8392F,
        chub: 0.96,
        head: 1.0,
        ears: 1.08,
        tail: 1.05,
        fluff: 0.95,
        says: "MRROW!",
    },
    Style {
        id: "smoke",
        name: "银虎斑",
        english_name: "Smoke",
        pattern: Pattern::Tabby,
        fur: 0x8E97A3,
        fur2: 0x59626F,
        eye: 0xF2D24B,
        pupil: 0x15181C,
        pupil_size: 0.66,
        eye_size: 1.0,
        outline: 0xFAFAF7,
        outline_width: 1.0,
        inner: 0xC8A3A6,
        nose: true,
        accent: 0xF2D24B,
        accessory: Accessory::Collar,
        accessory_color: 0xD8392F,
        chub: 1.1,
        head: 1.0,
        ears: 1.0,
        tail: 1.0,
        fluff: 1.0,
        says: "PURR!",
    },
];

impl Style {
    pub fn by_id(id: &str) -> &'static Style {
        BUILTINS.iter().find(|s| s.id == id).unwrap_or(&BUILTINS[0])
    }

    pub fn by_index(idx: usize) -> &'static Style {
        &BUILTINS[idx % BUILTINS.len()]
    }

    pub const fn rgb(hex: u32) -> (u8, u8, u8) {
        (
            ((hex >> 16) & 0xFF) as u8,
            ((hex >> 8) & 0xFF) as u8,
            (hex & 0xFF) as u8,
        )
    }

    pub fn vec(hex: u32) -> V4 {
        let (r, g, b) = Self::rgb(hex);
        V4::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }
}
