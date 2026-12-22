use spinner_core::state::ThemeKind;

use crate::ui::theme::BundledThemeSpec;

pub(crate) const FALLBACK_SPEC: BundledThemeSpec = BundledThemeSpec {
    surface: (0x18, 0x18, 0x18),
    ink: (0xff, 0xff, 0xff),
    accent: (0xee, 0x7c, 0x37),
    diff_added: (0x40, 0xc9, 0x77),
    diff_removed: (0xfa, 0x42, 0x3e),
    skill: (0xad, 0x7b, 0xf9),
    contrast: 60,
};

const SPECS_A: &[(ThemeKind, BundledThemeSpec)] = &[
    (ThemeKind::Codex, FALLBACK_SPEC),
    (
        ThemeKind::Absolutely,
        BundledThemeSpec {
            surface: (0x2d, 0x2d, 0x2b),
            ink: (0xf9, 0xf9, 0xf7),
            accent: (0xcc, 0x7d, 0x5e),
            diff_added: (0x00, 0xc8, 0x53),
            diff_removed: (0xff, 0x5f, 0x38),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Ayu,
        BundledThemeSpec {
            surface: (0x10, 0x14, 0x1c),
            ink: (0xbf, 0xbd, 0xb6),
            accent: (0xe6, 0xb4, 0x50),
            diff_added: (0x70, 0xbf, 0x56),
            diff_removed: (0xf2, 0x6d, 0x78),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Catppuccin,
        BundledThemeSpec {
            surface: (0x1e, 0x1e, 0x2e),
            ink: (0xcd, 0xd6, 0xf4),
            accent: (0xcb, 0xa6, 0xf7),
            diff_added: (0xa6, 0xe3, 0xa1),
            diff_removed: (0xf3, 0x8b, 0xa8),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Dracula,
        BundledThemeSpec {
            surface: (0x28, 0x2a, 0x36),
            ink: (0xf8, 0xf8, 0xf2),
            accent: (0xff, 0x79, 0xc6),
            diff_added: (0x50, 0xfa, 0x7b),
            diff_removed: (0xff, 0x55, 0x55),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Everforest,
        BundledThemeSpec {
            surface: (0x2d, 0x35, 0x3b),
            ink: (0xd3, 0xc6, 0xaa),
            accent: (0xa7, 0xc0, 0x80),
            diff_added: (0xa7, 0xc0, 0x80),
            diff_removed: (0xe6, 0x7e, 0x80),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Github,
        BundledThemeSpec {
            surface: (0x0d, 0x11, 0x17),
            ink: (0xe6, 0xed, 0xf3),
            accent: (0x1f, 0x6f, 0xeb),
            diff_added: (0x3f, 0xb9, 0x50),
            diff_removed: (0xf8, 0x51, 0x49),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Gruvbox,
        BundledThemeSpec {
            surface: (0x28, 0x28, 0x28),
            ink: (0xeb, 0xdb, 0xb2),
            accent: (0x45, 0x85, 0x88),
            diff_added: (0xeb, 0xdb, 0xb2),
            diff_removed: (0xcc, 0x24, 0x1d),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Linear,
        BundledThemeSpec {
            surface: (0x0f, 0x0f, 0x11),
            ink: (0xe3, 0xe4, 0xe6),
            accent: (0x60, 0x6a, 0xcc),
            diff_added: (0x69, 0xc9, 0x67),
            diff_removed: (0xff, 0x7e, 0x78),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Lobster,
        BundledThemeSpec {
            surface: (0x11, 0x18, 0x27),
            ink: (0xe4, 0xe4, 0xe7),
            accent: (0xff, 0x5c, 0x5c),
            diff_added: (0x22, 0xc5, 0x5e),
            diff_removed: (0xff, 0x5c, 0x5c),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Material,
        BundledThemeSpec {
            surface: (0x21, 0x21, 0x21),
            ink: (0xee, 0xff, 0xff),
            accent: (0x80, 0xcb, 0xc4),
            diff_added: (0xc3, 0xe8, 0x8d),
            diff_removed: (0xf0, 0x71, 0x78),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Matrix,
        BundledThemeSpec {
            surface: (0x04, 0x08, 0x05),
            ink: (0xb8, 0xff, 0xca),
            accent: (0x1e, 0xff, 0x5a),
            diff_added: (0x1e, 0xff, 0x5a),
            diff_removed: (0xfa, 0x42, 0x3e),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::Monokai,
        BundledThemeSpec {
            surface: (0x27, 0x28, 0x22),
            ink: (0xf8, 0xf8, 0xf2),
            accent: (0x99, 0x94, 0x7c),
            diff_added: (0x86, 0xb4, 0x2b),
            diff_removed: (0xc4, 0x26, 0x5e),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
    (
        ThemeKind::NightOwl,
        BundledThemeSpec {
            surface: (0x01, 0x16, 0x27),
            ink: (0xd6, 0xde, 0xeb),
            accent: (0x44, 0x59, 0x6b),
            diff_added: (0xc5, 0xe4, 0x78),
            diff_removed: (0xef, 0x53, 0x50),
            skill: (0xad, 0x7b, 0xf9),
            contrast: 60,
        },
    ),
];

pub(crate) fn spec_for_a(kind: ThemeKind) -> Option<BundledThemeSpec> {
    SPECS_A.iter().find(|(k, _)| *k == kind).map(|(_, s)| *s)
}
