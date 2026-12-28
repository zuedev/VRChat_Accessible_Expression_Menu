//! Stands in for VRChat so the app can be tried without it. It uses the same OSC
//! library as the app, so it proves the app's logic, not compatibility with VRChat.
//!
//! Run with: cargo run --example fake_vrchat

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use vrchat_osc::{
    models::{OscNode, OscRootNode, OscType as NodeType, OscTypeTag, OscValue},
    rosc::{OscMessage, OscPacket, OscType},
    ServiceType, VRChatOsc,
};

const AVATAR: &str = "avtr_00000000-0000-0000-0000-000000000000";

fn leaf(path: &str, kind: NodeType, value: OscValue) -> OscNode {
    OscNode {
        full_path: path.into(),
        osc_type: Some(OscTypeTag::new(vec![kind])),
        value: Some(vec![value]),
        ..Default::default()
    }
}

#[tokio::main]
async fn main() -> Result<(), vrchat_osc::Error> {
    let osc = Arc::new(VRChatOsc::new(None).await?);
    let app: Arc<Mutex<Option<SocketAddr>>> = Arc::default();

    osc.on_connect({
        let app = app.clone();
        move |service| {
            if let ServiceType::Osc(s) = service {
                if s.name().eq_ignore_ascii_case("AccessibleExpressionMenu") {
                    println!("found the app at {}", s.addr());
                    *app.lock().unwrap() = Some(s.addr());
                }
            }
        }
    })
    .await;

    let tree = OscRootNode::new()
        .add_node(leaf(
            "/avatar/change",
            NodeType::OscString,
            OscValue::String(AVATAR.into()),
        ))
        .add_node(leaf(
            "/avatar/parameters/TestToggle",
            NodeType::True,
            OscValue::Bool(false),
        ));
    let runtime = tokio::runtime::Handle::current();
    let echo = osc.clone();
    osc.register("VRChat-Client-FAKE", tree, move |packet| {
        let OscPacket::Message(OscMessage { addr, args }) = packet else {
            return;
        };
        let Some(OscType::Bool(on)) = args.first().cloned() else {
            return;
        };
        println!("received {addr} = {on}");
        if let Some(target) = *app.lock().unwrap() {
            let echo = echo.clone();
            runtime.spawn(async move {
                let reply = OscPacket::Message(OscMessage {
                    addr,
                    args: vec![OscType::Bool(on)],
                });
                if let Err(error) = echo.send_to_addr(reply, target).await {
                    eprintln!("could not reply: {error}");
                }
            });
        }
    })
    .await?;

    println!("fake VRChat is running; stop it with Ctrl+C");
    std::future::pending::<()>().await;
    Ok(())
}
