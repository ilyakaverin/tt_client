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
            Self::Starting => "Starting service…",
            Self::RunningUnverified => "Service running · VPN unverified",
            Self::Stopping => "Stopping service…",
            Self::Failed => "Service failed",
            Self::Busy => "Service busy",
        }
    }

    pub fn button_label(self) -> &'static str {
        match self {
            Self::RunningUnverified => "Disconnect",
            Self::Starting => "Starting…",
            Self::Stopping => "Stopping…",
            Self::Failed => "Retry",
            Self::Busy => "Please wait…",
            _ => "Connect",
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Controls {
    pub service: ServiceState,
    pub pending: Option<Operation>,
    pub has_profile: Option<bool>,
    pub routing_pending: bool,
}

impl Controls {
    pub fn action(self) -> Option<Operation> {
        let action = self.service.action();
        if self.pending.is_some()
            || self.routing_pending
            || (self.has_profile == Some(false) && action == Some(Operation::Start))
        {
            None
        } else {
            action
        }
    }

    pub fn can_change_routing(self) -> bool {
        self.has_profile == Some(true)
            && !self.routing_pending
            && self.pending.is_none()
            && self.service.action() == Some(Operation::Start)
    }

    pub fn button_label(self) -> &'static str {
        match self.pending {
            Some(Operation::Start) => "Starting…",
            Some(Operation::Stop) => "Stopping…",
            None => self.service.button_label(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn pending_request_disables_primary_action() {
        let controls = Controls {
            service: ServiceState::Inactive,
            pending: Some(Operation::Start),
            has_profile: None,
            routing_pending: false,
        };
        assert_eq!(controls.action(), None);
        assert_eq!(controls.button_label(), "Starting…");
    }
}
