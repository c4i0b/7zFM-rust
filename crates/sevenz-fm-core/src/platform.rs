#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    X11,
    Wayland,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendDecision {
    pub backend: Backend,
    pub native_wayland_notice: bool,
}

pub fn backend_decision(
    display: Option<&str>,
    wayland_display: Option<&str>,
    wayland_socket: Option<&str>,
    wayland_opt_in: Option<&str>,
) -> BackendDecision {
    let x11 = display.is_some_and(|value| !value.is_empty());
    let wayland = wayland_display.is_some_and(|value| !value.is_empty())
        || wayland_socket.is_some_and(|value| !value.is_empty());
    let opt_in = wayland_opt_in.is_some_and(|value| value.trim() == "1");
    let backend = if opt_in || !x11 {
        Backend::Wayland
    } else {
        Backend::X11
    };
    BackendDecision {
        backend,
        native_wayland_notice: wayland && backend == Backend::Wayland,
    }
}

impl BackendDecision {
    pub fn from_env() -> Self {
        backend_decision(
            std::env::var("DISPLAY").ok().as_deref(),
            std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
            std::env::var("WAYLAND_SOCKET").ok().as_deref(),
            std::env::var("SEVENZ_FM_WAYLAND").ok().as_deref(),
        )
    }
}

pub const fn open_outside_program() -> &'static str {
    #[cfg(windows)]
    {
        "explorer"
    }
    #[cfg(target_os = "macos")]
    {
        "open"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "xdg-open"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x11_is_preferred_when_a_display_and_wayland_are_both_available() {
        let decision = backend_decision(Some(":0"), Some("wayland-1"), None, None);
        assert_eq!(decision.backend, Backend::X11);
        assert!(!decision.native_wayland_notice);
    }

    #[test]
    fn opt_in_keeps_native_wayland_with_a_notice_even_with_a_display() {
        let decision = backend_decision(Some(":0"), Some("wayland-1"), None, Some("1"));
        assert_eq!(decision.backend, Backend::Wayland);
        assert!(decision.native_wayland_notice);
    }

    #[test]
    fn native_wayland_without_a_display_gets_a_notice() {
        let decision = backend_decision(None, Some("wayland-1"), None, None);
        assert_eq!(decision.backend, Backend::Wayland);
        assert!(decision.native_wayland_notice);
    }

    #[test]
    fn a_wayland_socket_counts_as_wayland_but_an_empty_display_does_not_count_as_x11() {
        let socket = backend_decision(None, None, Some("/tmp/wayland-0"), None);
        assert_eq!(socket.backend, Backend::Wayland);
        assert!(socket.native_wayland_notice);
        let empty = backend_decision(Some(""), Some(""), None, None);
        assert_eq!(empty.backend, Backend::Wayland);
        assert!(!empty.native_wayland_notice);
    }

    #[test]
    fn an_unrecognized_opt_in_value_does_not_force_wayland() {
        let decision = backend_decision(Some(":0"), Some("wayland-1"), None, Some("yes"));
        assert_eq!(decision.backend, Backend::X11);
        assert!(!decision.native_wayland_notice);
    }
}
