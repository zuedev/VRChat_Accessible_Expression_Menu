//! What the app currently knows about VRChat, and which toggle it controls.

use std::collections::HashMap;

use serde::Serialize;

use crate::vrc::{Event, Kind, Parameter, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToggleState {
    On,
    Off,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub connected: bool,
    pub avatar_id: Option<String>,
    pub parameter: Option<String>,
    /// Whether the current avatar has the chosen parameter as a Bool.
    pub available: bool,
    pub state: ToggleState,
    /// A value we sent that VRChat has not reported back yet.
    pub sent: Option<bool>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
    #[error("VRChat is not connected yet.")]
    NotConnected,
    #[error("This avatar has no parameter named \"{0}\". Names are case-sensitive.")]
    NotFound(String),
    #[error("\"{0}\" is not a Bool parameter.")]
    NotBool(String),
    #[error("Choose a toggle first.")]
    NothingChosen,
}

#[derive(Default)]
pub struct Session {
    connected: bool,
    avatar_id: Option<String>,
    parameters: Vec<Parameter>,
    /// Values VRChat sent over OSC for this avatar.
    reported: HashMap<String, Value>,
    /// An avatar ID seen in one listing that contradicts `avatar_id`.
    contradiction: Option<String>,
    chosen: Option<String>,
    sent: Option<bool>,
}

impl Session {
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Lost => {
                let chosen = self.chosen.take();
                *self = Self {
                    chosen,
                    ..Self::default()
                };
            }
            Event::AvatarChanged(id) => {
                // VRChat sends this again when the same avatar is reloaded or reset.
                self.start_avatar(Some(id));
            }
            Event::Listing {
                avatar_id,
                parameters,
            } => {
                if avatar_id.is_some() && avatar_id != self.avatar_id {
                    // A listing can lag behind an avatar change, so a known ID is
                    // only replaced when two listings in a row agree.
                    if self.avatar_id.is_some() && self.contradiction != avatar_id {
                        self.contradiction = avatar_id;
                        return;
                    }
                    self.start_avatar(avatar_id);
                }
                self.contradiction = None;
                self.connected = true;
                self.parameters = parameters;
            }
            Event::ParameterChanged { name, value } => {
                if self.chosen.as_ref() == Some(&name) {
                    self.sent = None;
                }
                self.reported.insert(name, value);
            }
        }
    }

    fn start_avatar(&mut self, id: Option<String>) {
        self.avatar_id = id;
        self.parameters.clear();
        self.reported.clear();
        self.contradiction = None;
        self.sent = None;
    }

    pub fn choose(&mut self, name: &str) -> Result<(), SessionError> {
        if !self.connected {
            return Err(SessionError::NotConnected);
        }
        let name = name.trim();
        // VRChat is reported to replace spaces with underscores in OSC addresses.
        let address_name = name.replace(' ', "_");
        let parameter = self
            .find(name)
            .or_else(|| self.find(&address_name))
            .ok_or_else(|| SessionError::NotFound(name.to_owned()))?;
        if parameter.kind != Kind::Bool {
            return Err(SessionError::NotBool(name.to_owned()));
        }
        self.chosen = Some(parameter.name.clone());
        self.sent = None;
        Ok(())
    }

    /// Records that `on` is about to be sent and returns the parameter to send it to.
    pub fn begin_send(&mut self, on: bool) -> Result<String, SessionError> {
        let name = self.chosen.clone().ok_or(SessionError::NothingChosen)?;
        if !self.connected {
            return Err(SessionError::NotConnected);
        }
        if !self.available() {
            return Err(SessionError::NotFound(name));
        }
        self.sent = Some(on);
        Ok(name)
    }

    pub fn send_failed(&mut self) {
        self.sent = None;
    }

    fn find(&self, name: &str) -> Option<&Parameter> {
        self.parameters.iter().find(|p| p.name == name)
    }

    fn chosen_parameter(&self) -> Option<&Parameter> {
        self.find(self.chosen.as_ref()?)
            .filter(|p| p.kind == Kind::Bool)
    }

    fn available(&self) -> bool {
        self.chosen_parameter().is_some()
    }

    fn state(&self) -> ToggleState {
        let Some(parameter) = self.chosen_parameter() else {
            return ToggleState::Unknown;
        };
        match (self.reported.get(&parameter.name), &parameter.value) {
            (Some(Value::Bool(true)), _) => ToggleState::On,
            (Some(Value::Bool(false)), _) => ToggleState::Off,
            // OSCQuery reports false for parameters that have not changed since the
            // avatar loaded, whatever their real value, so only true is evidence.
            (None, Some(Value::Bool(true))) => ToggleState::On,
            _ => ToggleState::Unknown,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            connected: self.connected,
            avatar_id: self.avatar_id.clone(),
            parameter: self.chosen.clone(),
            available: self.available(),
            state: self.state(),
            sent: self.sent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(id: &str, value: bool) -> Event {
        Event::Listing {
            avatar_id: Some(id.into()),
            parameters: vec![
                Parameter {
                    name: "TestToggle".into(),
                    kind: Kind::Bool,
                    value: Some(Value::Bool(value)),
                },
                Parameter {
                    name: "cube_toggle".into(),
                    kind: Kind::Bool,
                    value: None,
                },
                Parameter {
                    name: "Hue".into(),
                    kind: Kind::Float,
                    value: None,
                },
            ],
        }
    }

    fn changed(value: bool) -> Event {
        Event::ParameterChanged {
            name: "TestToggle".into(),
            value: Value::Bool(value),
        }
    }

    fn ready(value: bool) -> Session {
        let mut session = Session::default();
        session.apply(listing("avtr_a", value));
        session.choose("TestToggle").unwrap();
        session
    }

    #[test]
    fn an_unproven_false_is_unknown_but_true_is_on() {
        assert_eq!(ready(false).snapshot().state, ToggleState::Unknown);
        assert_eq!(ready(true).snapshot().state, ToggleState::On);
    }

    #[test]
    fn an_osc_report_beats_later_listings() {
        let mut session = ready(true);
        session.apply(changed(false));
        session.apply(listing("avtr_a", true));
        assert_eq!(session.snapshot().state, ToggleState::Off);
    }

    #[test]
    fn a_sent_value_waits_for_vrchat() {
        let mut session = ready(false);
        assert_eq!(session.begin_send(true).as_deref(), Ok("TestToggle"));
        let snapshot = session.snapshot();
        assert_eq!(
            (snapshot.state, snapshot.sent),
            (ToggleState::Unknown, Some(true))
        );
        session.apply(changed(true));
        let snapshot = session.snapshot();
        assert_eq!((snapshot.state, snapshot.sent), (ToggleState::On, None));
    }

    #[test]
    fn choosing_checks_name_and_type() {
        let mut session = Session::default();
        assert_eq!(session.choose("Hue"), Err(SessionError::NotConnected));
        session.apply(listing("avtr_a", false));
        assert_eq!(
            session.choose("Hue"),
            Err(SessionError::NotBool("Hue".into()))
        );
        assert_eq!(
            session.choose("Nope"),
            Err(SessionError::NotFound("Nope".into()))
        );
        assert_eq!(session.choose(" cube toggle "), Ok(()));
        assert_eq!(session.snapshot().parameter.as_deref(), Some("cube_toggle"));
    }

    #[test]
    fn a_stale_listing_does_not_undo_an_avatar_change() {
        let mut session = ready(true);
        session.apply(Event::AvatarChanged("avtr_b".into()));
        session.apply(listing("avtr_a", true));
        let snapshot = session.snapshot();
        assert_eq!(snapshot.avatar_id.as_deref(), Some("avtr_b"));
        assert!(!snapshot.available);
        session.apply(listing("avtr_b", false));
        assert!(session.snapshot().available);
    }

    #[test]
    fn a_repeated_listing_corrects_a_missed_avatar_change() {
        let mut session = ready(true);
        session.apply(listing("avtr_b", false));
        assert_eq!(session.snapshot().avatar_id.as_deref(), Some("avtr_a"));
        session.apply(listing("avtr_b", false));
        assert_eq!(session.snapshot().avatar_id.as_deref(), Some("avtr_b"));
    }

    #[test]
    fn losing_vrchat_forgets_values_but_keeps_the_choice() {
        let mut session = ready(true);
        session.apply(Event::Lost);
        let snapshot = session.snapshot();
        assert!(!snapshot.connected);
        assert_eq!(snapshot.state, ToggleState::Unknown);
        assert_eq!(session.begin_send(true), Err(SessionError::NotConnected));
        session.apply(listing("avtr_a", true));
        assert_eq!(session.snapshot().state, ToggleState::On);
    }
}
