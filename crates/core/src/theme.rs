//! Named color roles. The same sRGB tokens are consumed by all visual hosts.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Theme {
    pub name: &'static str,
    pub background: u32,
    pub surface: u32,
    pub foreground: u32,
    pub muted: u32,
    pub line: u32,
    pub accent: u32,
    pub positive: u32,
    pub warning: u32,
    pub error: u32,
}
pub const THEMES: &[Theme] = &[
    Theme {
        name: "暮色",
        background: 0x111619,
        surface: 0x1a2124,
        foreground: 0xeff2eb,
        muted: 0xa2b1b3,
        line: 0x55696b,
        accent: 0xff956f,
        positive: 0x93deb4,
        warning: 0xf8cb78,
        error: 0xff9c9c,
    },
    Theme {
        name: "深海",
        background: 0x101625,
        surface: 0x1a2338,
        foreground: 0xe8effd,
        muted: 0xabbad7,
        line: 0x5e7093,
        accent: 0x82d5fa,
        positive: 0x84dfcc,
        warning: 0xf5d892,
        error: 0xffa2af,
    },
    Theme {
        name: "纸墨",
        background: 0xf1ede3,
        surface: 0xfffcf6,
        foreground: 0x202722,
        muted: 0x555d55,
        line: 0x8d9488,
        accent: 0x9e3317,
        positive: 0x116146,
        warning: 0x764700,
        error: 0xb11c2c,
    },
    Theme {
        name: "高对比",
        background: 0x000000,
        surface: 0x000000,
        foreground: 0xffffff,
        muted: 0xffffff,
        line: 0xffffff,
        accent: 0xffff00,
        positive: 0x00ffff,
        warning: 0xffff00,
        error: 0xffa6cd,
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub theme: usize,
    pub motion: bool,
    pub art: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: 0,
            motion: true,
            art: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Art {
    pub frames: &'static [&'static str],
}
impl Art {
    pub fn frame(&self, index: usize) -> &'static str {
        if self.frames.is_empty() {
            ""
        } else {
            self.frames[index % self.frames.len()]
        }
    }
}
