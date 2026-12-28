//! [`VrcLink`] on top of the `vrchat_osc` crate.

use std::{
    future::Future,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::sync::{mpsc::UnboundedSender, Notify};
use vrchat_osc::{
    models::{OscNode, OscRootNode, OscType as NodeType, OscValue},
    rosc::{OscMessage, OscPacket, OscType},
    ServiceType, VRChatOsc,
};

use super::{Event, Kind, LinkError, LinkFuture, Parameter, Value, VrcLink, PARAMETER_PREFIX};

const SERVICE_NAME: &str = "AccessibleExpressionMenu";
const VRCHAT_PREFIX: &str = "VRChat-Client-";
const VRCHAT_PATTERN: &str = "VRChat-Client-*";
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
/// Avatar loading can stall VRChat, so one missed answer is not a disconnect.
const MISSES_BEFORE_LOST: u32 = 3;

#[derive(Default)]
struct Found {
    osc: Option<SocketAddr>,
    query: Option<SocketAddr>,
}

struct OscLink {
    osc: VRChatOsc,
    found: Arc<Mutex<Found>>,
}

/// Starts looking for VRChat and reports what happens through `events`.
pub async fn connect(events: UnboundedSender<Event>) -> Result<Arc<dyn VrcLink>, LinkError> {
    let osc = match VRChatOsc::new(None).await {
        Err(vrchat_osc::Error::NoValidInterface) => {
            VRChatOsc::new(Some(IpAddr::V4(Ipv4Addr::LOCALHOST))).await?
        }
        other => other?,
    };
    let found = Arc::new(Mutex::new(Found::default()));
    let poll_now = Arc::new(Notify::new());

    osc.on_connect({
        let (found, poll_now) = (found.clone(), poll_now.clone());
        move |service| {
            let mut found = found.lock().unwrap();
            match service {
                ServiceType::Osc(s) if is_vrchat(s.name()) => {
                    found.osc = Some(s.addr());
                }
                ServiceType::OscQuery(s) if is_vrchat(s.name()) => {
                    found.query = Some(s.addr());
                }
                _ => return,
            }
            poll_now.notify_one();
        }
    })
    .await;

    osc.register(SERVICE_NAME, OscRootNode::new().with_avatar(), {
        let (events, poll_now) = (events.clone(), poll_now.clone());
        move |packet| {
            for_each_message(packet, &mut |message| {
                if let Some(event) = to_event(&message) {
                    if matches!(event, Event::AvatarChanged(_)) {
                        poll_now.notify_one();
                    }
                    let _ = events.send(event);
                }
            })
        }
    })
    .await?;

    let link = Arc::new(OscLink { osc, found });
    tokio::spawn(poll(link.clone(), poll_now, events));
    Ok(link)
}

async fn poll(link: Arc<OscLink>, poll_now: Arc<Notify>, events: UnboundedSender<Event>) {
    let mut misses = 0;
    while !events.is_closed() {
        let _ = tokio::time::timeout(POLL_INTERVAL, poll_now.notified()).await;
        let addr = link.found.lock().unwrap().query;
        let Some(addr) = addr else {
            link.find_missed().await;
            continue;
        };
        let request = link.osc.get_parameter_from_addr("/avatar", addr);
        match tokio::time::timeout(REQUEST_TIMEOUT, request).await {
            Ok(Ok(node)) => {
                misses = 0;
                let _ = events.send(to_listing(&node));
            }
            _ => {
                misses += 1;
                if misses == MISSES_BEFORE_LOST {
                    let _ = events.send(Event::Lost);
                }
            }
        }
    }
}

impl OscLink {
    /// `VRChatOsc::new` starts looking before a callback can be set, so an instant
    /// reply reaches only the crate's own list. This picks such a reply up.
    async fn find_missed(&self) {
        let lookup = self.osc.get_parameter("/avatar", VRCHAT_PATTERN);
        if let Ok(services) = tokio::time::timeout(REQUEST_TIMEOUT, lookup).await {
            if let Some((service, _)) = services.into_iter().find(|(_, node)| node.is_ok()) {
                let mut found = self.found.lock().unwrap();
                found.query.get_or_insert(service.addr());
            }
        }
    }
}

impl VrcLink for OscLink {
    fn send<'a>(&'a self, name: &'a str, value: Value) -> LinkFuture<'a> {
        Box::pin(async move {
            let addr = self.found.lock().unwrap().osc;
            let message = OscMessage {
                addr: format!("{PARAMETER_PREFIX}{name}"),
                args: vec![match value {
                    Value::Bool(v) => OscType::Bool(v),
                    Value::Int(v) => OscType::Int(v),
                    Value::Float(v) => OscType::Float(v),
                }],
            };
            let packet = OscPacket::Message(message);
            match addr {
                Some(addr) => self.osc.send_to_addr(packet, addr).await?,
                // The address was missed in the same way as in `find_missed`.
                None if self.osc.send(packet, VRCHAT_PATTERN).await? == 0 => {
                    return Err(LinkError::NotConnected)
                }
                None => {}
            }
            Ok(())
        })
    }

    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.osc.shutdown())
    }
}

/// DNS names are not case-sensitive.
fn is_vrchat(service_name: &str) -> bool {
    service_name
        .get(..VRCHAT_PREFIX.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(VRCHAT_PREFIX))
}

fn for_each_message(packet: OscPacket, f: &mut impl FnMut(OscMessage)) {
    match packet {
        OscPacket::Message(message) => f(message),
        OscPacket::Bundle(bundle) => {
            for packet in bundle.content {
                for_each_message(packet, f);
            }
        }
    }
}

fn to_event(message: &OscMessage) -> Option<Event> {
    let argument = message.args.first()?;
    if message.addr == "/avatar/change" {
        return match argument {
            OscType::String(id) => Some(Event::AvatarChanged(id.clone())),
            _ => None,
        };
    }
    Some(Event::ParameterChanged {
        name: message.addr.strip_prefix(PARAMETER_PREFIX)?.to_owned(),
        value: match argument {
            OscType::Bool(v) => Value::Bool(*v),
            OscType::Int(v) => Value::Int(*v),
            OscType::Float(v) => Value::Float(*v),
            _ => return None,
        },
    })
}

/// `avatar` is the `/avatar` node. Fetching it whole keeps the ID and the
/// parameters consistent with each other.
fn to_listing(avatar: &OscNode) -> Event {
    let avatar_id = avatar
        .contents
        .get("change")
        .and_then(|node| node.value.as_ref()?.first())
        .and_then(|value| match value {
            OscValue::String(id) if !id.is_empty() => Some(id.clone()),
            _ => None,
        });
    let mut parameters = Vec::new();
    if let Some(node) = avatar.contents.get("parameters") {
        collect(node, &mut parameters);
    }
    Event::Listing {
        avatar_id,
        parameters,
    }
}

/// Parameter names may contain `/`, which OSCQuery turns into nested nodes.
fn collect(node: &OscNode, out: &mut Vec<Parameter>) {
    let kind = node.get_single_osc_type().and_then(|t| match t {
        NodeType::True | NodeType::False => Some(Kind::Bool),
        NodeType::Int32 => Some(Kind::Int),
        NodeType::Float32 => Some(Kind::Float),
        _ => None,
    });
    if let (Some(kind), Some(name)) = (kind, node.full_path.strip_prefix(PARAMETER_PREFIX)) {
        // JSON does not distinguish 0 from 0.0, so the declared type decides.
        let value = node.value.as_ref().and_then(|v| match (kind, v.first()?) {
            (Kind::Bool, OscValue::Bool(v)) => Some(Value::Bool(*v)),
            (Kind::Int, OscValue::Int(v)) => Some(Value::Int(*v)),
            (Kind::Float, OscValue::Int(v)) => Some(Value::Float(*v as f32)),
            (Kind::Float, OscValue::Float(v)) => Some(Value::Float(*v as f32)),
            _ => None,
        });
        out.push(Parameter {
            name: name.to_owned(),
            kind,
            value,
        });
    }
    for child in node.contents.values() {
        collect(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(addr: &str, arg: OscType) -> OscMessage {
        OscMessage {
            addr: addr.into(),
            args: vec![arg],
        }
    }

    #[test]
    fn reads_avatar_and_parameter_messages() {
        assert_eq!(
            to_event(&message("/avatar/change", OscType::String("avtr_1".into()))),
            Some(Event::AvatarChanged("avtr_1".into()))
        );
        assert_eq!(
            to_event(&message("/avatar/parameters/A/B", OscType::Bool(true))),
            Some(Event::ParameterChanged {
                name: "A/B".into(),
                value: Value::Bool(true)
            })
        );
        assert_eq!(to_event(&message("/tracking/x", OscType::Bool(true))), None);
    }

    #[test]
    fn reads_a_listing_with_nested_and_empty_values() {
        let node: OscNode = serde_json::from_str(
            r#"{"FULL_PATH":"/avatar","ACCESS":0,"CONTENTS":{
                "change":{"FULL_PATH":"/avatar/change","ACCESS":3,"TYPE":"s","VALUE":["avtr_1"]},
                "parameters":{"FULL_PATH":"/avatar/parameters","ACCESS":0,"CONTENTS":{
                    "Hat":{"FULL_PATH":"/avatar/parameters/Hat","ACCESS":3,"TYPE":"T","VALUE":[false]},
                    "Hue":{"FULL_PATH":"/avatar/parameters/Hue","ACCESS":3,"TYPE":"f","VALUE":[0]},
                    "Odd":{"FULL_PATH":"/avatar/parameters/Odd","ACCESS":3,"TYPE":"i","VALUE":[{}]},
                    "A":{"FULL_PATH":"/avatar/parameters/A","ACCESS":0,"CONTENTS":{
                        "B":{"FULL_PATH":"/avatar/parameters/A/B","ACCESS":3,"TYPE":"T","VALUE":[true]}}}
                }}}}"#,
        )
        .unwrap();
        let Event::Listing {
            avatar_id,
            mut parameters,
        } = to_listing(&node)
        else {
            panic!("expected a listing");
        };
        parameters.sort_by(|a, b| a.name.cmp(&b.name));
        let expected = [
            ("A/B", Kind::Bool, Some(Value::Bool(true))),
            ("Hat", Kind::Bool, Some(Value::Bool(false))),
            ("Hue", Kind::Float, Some(Value::Float(0.0))),
            ("Odd", Kind::Int, None),
        ]
        .map(|(name, kind, value)| Parameter {
            name: name.into(),
            kind,
            value,
        });
        assert_eq!(avatar_id.as_deref(), Some("avtr_1"));
        assert_eq!(parameters, expected);
    }
}
