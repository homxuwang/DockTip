import Foundation

enum CatPattern: Int {
    case solid = 0, tabby = 1, tuxedo = 2, patches = 3, points = 4
}

/// Built-in cat coat presets matching the Windows Rust implementation.
struct CatStyle {
    let id: String
    let name: String
    let englishName: String
    let pattern: CatPattern
    let fur: UInt32
    let fur2: UInt32
    let eye: UInt32
    let accent: UInt32

    static let builtins: [CatStyle] = [
        CatStyle(id: "marmalade", name: "大橘", englishName: "Marmalade", pattern: .tabby, fur: 0xF08C2E, fur2: 0xB9531A, eye: 0xFFFFFF, accent: 0xF08C2E),
        CatStyle(id: "midnight", name: "小黑", englishName: "Midnight", pattern: .solid, fur: 0x0A0A0C, fur2: 0x2A2A2A, eye: 0xE5B437, accent: 0xE5B437),
        CatStyle(id: "tuxedo", name: "奶牛猫", englishName: "Tuxedo", pattern: .tuxedo, fur: 0x17181C, fur2: 0xFBFAF6, eye: 0x8CCB5E, accent: 0x8CCB5E),
        CatStyle(id: "calico", name: "三花", englishName: "Calico", pattern: .patches, fur: 0xFBF5EA, fur2: 0xE58A3A, eye: 0x5B9E6B, accent: 0xE58A3A),
        CatStyle(id: "siamese", name: "暹罗", englishName: "Siamese", pattern: .points, fur: 0xEFE2CC, fur2: 0x4A382F, eye: 0x6FB6E8, accent: 0x6FB6E8),
        CatStyle(id: "smoke", name: "银虎斑", englishName: "Smoke", pattern: .tabby, fur: 0x8E97A3, fur2: 0x59626F, eye: 0xF2D24B, accent: 0xF2D24B),
    ]
}
