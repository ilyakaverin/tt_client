//! Pure service state model. A running service is not a verified tunnel.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Start,
    Stop,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    #[default]
    Unknown,
    Missing,
    Unavailable,
    Inactive,
    Starting,
    RunningUnverified,
    Stopping,
    Failed,
    Busy,
}

impl ServiceState {
    pub fn from_unit(load: &str, active: &str, job_id: u32, job_type: &str) -> Self {
        match load {
            "not-found" => return Self::Missing,
            "loaded" => {}
            _ => return Self::Unavailable,
        }

        if job_id != 0 {
            return match job_type {
                "start" => Self::Starting,
                "stop" => Self::Stopping,
                _ => Self::Busy,
            };
        }

        match active {
            "inactive" => Self::Inactive,
            "activating" => Self::Starting,
            "active" => Self::RunningUnverified,
            "deactivating" => Self::Stopping,
            "failed" => Self::Failed,
            "reloading" | "refreshing" => Self::Busy,
            _ => Self::Unavailable,
        }
    }

    pub fn action(self) -> Option<Operation> {
        match self {
            Self::Inactive | Self::Failed => Some(Operation::Start),
            Self::RunningUnverified => Some(Operation::Stop),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Checking service…",
            Self::Missing => "Service not installed",
            Self::Unavailable => "Service state unavailable",
            Self::Inactive => "Disconnected",
            Self::Starting => "Connecting…",
            Self::RunningUnverified => "VPN service running",
            Self::Stopping => "Disconnecting…",
            Self::Failed => "Service failed",
            Self::Busy => "Service busy",
        }
    }
}

/// The core's own report for the running service invocation. It reflects
/// the core's state machine at the time of the report, not a route check.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CoreReport {
    /// Nothing recognized yet for this invocation.
    #[default]
    Pending,
    Connected,
    Recovering,
    /// The service log cannot be followed, so no report can arrive.
    Unreadable,
}

/// What the main window shows for the selected profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Checking,
    Missing,
    Unavailable,
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Unconfirmed,
    Disconnecting,
    Failed,
    Busy,
}

impl Connection {
    /// Connected only when the current invocation's latest report says so.
    pub fn new(service: ServiceState, core: CoreReport) -> Self {
        match service {
            ServiceState::Unknown => Self::Checking,
            ServiceState::Missing => Self::Missing,
            ServiceState::Unavailable => Self::Unavailable,
            ServiceState::Inactive => Self::Disconnected,
            ServiceState::Starting => Self::Connecting,
            ServiceState::Stopping => Self::Disconnecting,
            ServiceState::Failed => Self::Failed,
            ServiceState::Busy => Self::Busy,
            ServiceState::RunningUnverified => match core {
                CoreReport::Pending => Self::Connecting,
                CoreReport::Connected => Self::Connected,
                CoreReport::Recovering => Self::Reconnecting,
                CoreReport::Unreadable => Self::Unconfirmed,
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Checking => "Checking service…",
            Self::Missing => "Service not installed",
            Self::Unavailable => "Service state unavailable",
            Self::Disconnected => "Disconnected",
            Self::Connecting => "Connecting…",
            Self::Connected => "Connected",
            Self::Reconnecting => "Reconnecting…",
            Self::Unconfirmed => "Connection not confirmed",
            Self::Disconnecting => "Disconnecting…",
            Self::Failed => "Service failed",
            Self::Busy => "Service busy",
        }
    }

    /// Text shown under the profile list for states that need attention.
    pub fn note(self) -> Option<&'static str> {
        match self {
            Self::Missing => Some("The VPN service is not installed."),
            Self::Unavailable => Some("The VPN service state is unavailable."),
            Self::Reconnecting => Some("Connection lost. Reconnecting…"),
            Self::Unconfirmed => {
                Some("The VPN service is running, but its connection status cannot be read.")
            }
            Self::Failed => Some("The VPN service failed. Click the profile to retry."),
            Self::Busy => Some("The VPN service is busy."),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connected_requires_a_core_report_for_the_running_service() {
        let running = ServiceState::RunningUnverified;
        assert_eq!(
            Connection::new(running, CoreReport::Pending),
            Connection::Connecting
        );
        assert_eq!(
            Connection::new(running, CoreReport::Connected),
            Connection::Connected
        );
        assert_eq!(
            Connection::new(running, CoreReport::Recovering),
            Connection::Reconnecting
        );
        assert_eq!(
            Connection::new(running, CoreReport::Unreadable),
            Connection::Unconfirmed
        );
        for service in [
            ServiceState::Unknown,
            ServiceState::Missing,
            ServiceState::Unavailable,
            ServiceState::Inactive,
            ServiceState::Starting,
            ServiceState::Stopping,
            ServiceState::Failed,
            ServiceState::Busy,
        ] {
            // A stale report never survives the service leaving the active state.
            assert_ne!(
                Connection::new(service, CoreReport::Connected),
                Connection::Connected
            );
        }
    }

    #[test]
    fn maps_service_states_without_claiming_connectivity() {
        assert_eq!(
            ServiceState::from_unit("loaded", "active", 0, ""),
            ServiceState::RunningUnverified
        );
        assert_eq!(
            ServiceState::from_unit("loaded", "inactive", 0, ""),
            ServiceState::Inactive
        );
        assert_eq!(
            ServiceState::from_unit("not-found", "inactive", 0, ""),
            ServiceState::Missing
        );
        assert_eq!(
            ServiceState::from_unit("masked", "inactive", 0, ""),
            ServiceState::Unavailable
        );
    }

    #[test]
    fn queued_jobs_override_stable_states() {
        assert_eq!(
            ServiceState::from_unit("loaded", "inactive", 1, "start"),
            ServiceState::Starting
        );
        assert_eq!(
            ServiceState::from_unit("loaded", "active", 2, "stop"),
            ServiceState::Stopping
        );
        assert_eq!(
            ServiceState::from_unit("loaded", "active", 3, "restart"),
            ServiceState::Busy
        );
    }

    #[test]
    fn only_stable_supported_states_allow_actions() {
        assert_eq!(ServiceState::Inactive.action(), Some(Operation::Start));
        assert_eq!(ServiceState::Failed.action(), Some(Operation::Start));
        assert_eq!(
            ServiceState::RunningUnverified.action(),
            Some(Operation::Stop)
        );
        for state in [
            ServiceState::Unknown,
            ServiceState::Missing,
            ServiceState::Unavailable,
            ServiceState::Starting,
            ServiceState::Stopping,
            ServiceState::Busy,
        ] {
            assert_eq!(state.action(), None);
        }
    }
}
