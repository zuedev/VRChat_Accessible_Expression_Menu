//! The app's only view of VRChat. Everything else depends on these types, so the
//! OSC library behind them can be replaced.

mod osc_link;

use std::{future::Future, pin::Pin};

pub use osc_link::connect;

pub const PARAMETER_PREFIX: &str = "/avatar/parameters/";

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i32),
    Float(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Int,
    Float,
}

/// A parameter as listed by OSCQuery.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    /// The OSC address without [`PARAMETER_PREFIX`].
    pub name: String,
    pub kind: Kind,
    /// OSCQuery has been seen to report `false` or 0 for parameters that have not
    /// changed since the avatar loaded, so treat those values as unproven.
    pub value: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// VRChat answered an OSCQuery request.
    Listing {
        avatar_id: Option<String>,
        parameters: Vec<Parameter>,
    },
    /// VRChat stopped answering, or was never there.
    Lost,
    /// VRChat announced a new avatar over OSC.
    AvatarChanged(String),
    /// VRChat sent a parameter value over OSC.
    ParameterChanged { name: String, value: Value },
}

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("VRChat is not connected.")]
    NotConnected,
    #[error("Could not talk to VRChat: {0}")]
    Osc(#[from] vrchat_osc::Error),
}

pub type LinkFuture<'a> = Pin<Box<dyn Future<Output = Result<(), LinkError>> + Send + 'a>>;

pub trait VrcLink: Send + Sync {
    /// Sends a value for a parameter. Success means it was sent, not that VRChat applied it.
    fn send<'a>(&'a self, name: &'a str, value: Value) -> LinkFuture<'a>;

    /// Tells VRChat that this app is going away.
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}
