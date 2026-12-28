//! Behaviour that differs between operating systems.

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[cfg(not(windows))]
#[path = "other.rs"]
mod imp;

/// Which program has keyboard focus. Other programs are deliberately not named,
/// so a focus log is safe to share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Foreground {
    ThisApp,
    VrChat,
    Other,
    /// This system cannot tell us, or nothing has focus.
    Unknown,
}

impl std::fmt::Display for Foreground {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ThisApp => "this app",
            Self::VrChat => "VRChat",
            Self::Other => "another program",
            Self::Unknown => "unknown",
        })
    }
}

pub use imp::foreground;
