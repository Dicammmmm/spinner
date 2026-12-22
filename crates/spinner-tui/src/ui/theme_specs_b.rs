use spinner_core::state::ThemeKind;

use crate::ui::theme::BundledThemeSpec;

const SPECS_B: &[(ThemeKind, BundledThemeSpec)] = &[
    (
        ThemeKind::Nord,
        BundledThemeSpec {
            surface: (0x2e, 0x34, 0x40),
            ink: (0xd8, 0xde, 0xe9),
            accent: (0x88, 0xc0, 0xd0),
            diff_added: (0xa3, 0xbe, 0x8c),
            diff_removed: (0xbf, 0x61, 0x6a),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Notion,
        BundledThemeSpec {
            surface: (0x19, 0x19, 0x19),
            ink: (0xd9, 0xd9, 0xd8),
            accent: (0x31, 0x83, 0xd8),
            diff_added: (0x4e, 0xc9, 0xb0),
            diff_removed: (0xfa, 0x42, 0x3e),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Og,
        BundledThemeSpec {
            surface: (0x34, 0x35, 0x41),
            ink: (0xd1, 0xd5, 0xdb),
            accent: (0x10, 0xa3, 0x7f),
            diff_added: (0x65, 0xc9, 0x9a),
            diff_removed: (0xf2, 0x8b, 0x82),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::One,
        BundledThemeSpec {
            surface: (0x28, 0x2c, 0x34),
            ink: (0xab, 0xb2, 0xbf),
            accent: (0x4d, 0x78, 0xcc),
            diff_added: (0x8c, 0xc2, 0x65),
            diff_removed: (0xe0, 0x55, 0x61),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Oscurange,
        BundledThemeSpec {
            surface: (0x0b, 0x0b, 0x0f),
            ink: (0xe6, 0xe6, 0xe6),
            accent: (0xf9, 0xb9, 0x8c),
            diff_added: (0x40, 0xc9, 0x77),
            diff_removed: (0xfa, 0x42, 0x3e),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Raycast,
        BundledThemeSpec {
            surface: (0x10, 0x10, 0x10),
            ink: (0xfe, 0xfe, 0xfe),
            accent: (0xff, 0x63, 0x63),
            diff_added: (0x59, 0xd4, 0x99),
            diff_removed: (0xff, 0x63, 0x63),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::RosePine,
        BundledThemeSpec {
            surface: (0x23, 0x21, 0x36),
            ink: (0xe0, 0xde, 0xf4),
            accent: (0xea, 0x9a, 0x97),
            diff_added: (0x9c, 0xcf, 0xd8),
            diff_removed: (0x90, 0x8c, 0xaa),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Sentry,
        BundledThemeSpec {
            surface: (0x2d, 0x29, 0x35),
            ink: (0xe6, 0xdf, 0xf9),
            accent: (0x70, 0x55, 0xf6),
            diff_added: (0x8e, 0xe6, 0xd7),
            diff_removed: (0xfa, 0x42, 0x3e),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Solarized,
        BundledThemeSpec {
            surface: (0x00, 0x2b, 0x36),
            ink: (0x83, 0x94, 0x96),
            accent: (0xd3, 0x01, 0x02),
            diff_added: (0x85, 0x99, 0x00),
            diff_removed: (0xdc, 0x32, 0x2f),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Temple,
        BundledThemeSpec {
            surface: (0x02, 0x12, 0x0c),
            ink: (0xc7, 0xe6, 0xda),
            accent: (0xe4, 0xf2, 0x22),
            diff_added: (0x40, 0xc9, 0x77),
            diff_removed: (0xfa, 0x42, 0x3e),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::TokyoNight,
        BundledThemeSpec {
            surface: (0x1a, 0x1b, 0x26),
            ink: (0xa9, 0xb1, 0xd6),
            accent: (0x3d, 0x59, 0xa1),
            diff_added: (0x44, 0x9d, 0xab),
            diff_removed: (0x91, 0x4c, 0x54),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Vercel,
        BundledThemeSpec {
            surface: (0x00, 0x00, 0x00),
            ink: (0xed, 0xed, 0xed),
            accent: (0x00, 0x6e, 0xfe),
            diff_added: (0x00, 0xad, 0x3a),
            diff_removed: (0xf1, 0x33, 0x42),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 50,
        },
    ),
    (
        ThemeKind::VscodePlus,
        BundledThemeSpec {
            surface: (0x1e, 0x1e, 0x1e),
            ink: (0xd4, 0xd4, 0xd4),
            accent: (0x00, 0x7a, 0xcc),
            diff_added: (0x36, 0x94, 0x32),
            diff_removed: (0xf4, 0x47, 0x47),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 50,
        },
    ),
    (
        ThemeKind::Xcode,
        BundledThemeSpec {
            surface: (0x1f, 0x1f, 0x24),
            ink: (0xff, 0xff, 0xff),
            accent: (0x54, 0x82, 0xff),
            diff_added: (0x67, 0xb7, 0xa4),
            diff_removed: (0xfc, 0x6a, 0x5d),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 50,
        },
    ),
];

pub(crate) fn spec_for_b(kind: ThemeKind) -> Option<BundledThemeSpec> {
    SPECS_B.iter().find(|(k, _)| *k == kind).map(|(_, s)| *s)
}
