//! Bluetooth pairing agent (`org.bluez.Agent1`, capability "DisplayOnly"), on its own system-bus connection
//! so that only calls meant for it arrive on its stream. BlueZ uses the agent of the client that calls
//! `Pair`, so pairing goes through this connection too. Headphones and mice pair without a question; a
//! keyboard asks for a code to be typed on it, which the shell shows. Anything that would need a yes/no or
//! an entry on this side is refused.

use tracing::{info, warn};
use zbus::{Connection, Message, ObjectPath, message::Type as MsgType};

pub const PATH: &str = "/org/rtshell/BluetoothAgent";

pub async fn start() -> zbus::Result<Connection> {
    let conn = Connection::system().await?;
    let manager = zbus::Proxy::new(&conn, "org.bluez", "/org/bluez", "org.bluez.AgentManager1").await?;
    let path = ObjectPath::from_static_str_unchecked(PATH);
    manager.call::<_, _, ()>("RegisterAgent", &(path, "DisplayOnly")).await?;
    info!("bluetooth: pairing agent registered");
    Ok(conn)
}

pub fn is_ours(msg: &Message) -> bool {
    let h = msg.header();
    h.message_type() == MsgType::MethodCall && h.path().is_some_and(|p| p.as_str() == PATH)
}

/// Answer one call from BlueZ; `pairing` is the device the user tapped. Returns the code to show, if any.
pub async fn handle(conn: &Connection, msg: &Message, pairing: Option<&str>) -> Option<String> {
    let h = msg.header();
    let member = h.member().map(|m| m.as_str().to_string()).unwrap_or_default();
    let body = msg.body();
    let ours = |device: &ObjectPath<'_>| Some(device.as_str()) == pairing;
    let mut code = None;
    let accept = match member.as_str() {
        "DisplayPasskey" => {
            let args = body.deserialize::<(ObjectPath<'_>, u32, u16)>().ok();
            code = args.filter(|a| ours(&a.0)).map(|a| format!("{:06}", a.1));
            true
        }
        "DisplayPinCode" => {
            let args = body.deserialize::<(ObjectPath<'_>, String)>().ok();
            code = args.filter(|a| ours(&a.0)).map(|a| a.1);
            true
        }
        "AuthorizeService" => body.deserialize::<(ObjectPath<'_>, String)>().is_ok_and(|a| ours(&a.0)),
        "RequestAuthorization" => body.deserialize::<ObjectPath<'_>>().is_ok_and(|d| ours(&d)),
        "Release" | "Cancel" => true,
        _ => false,
    };
    let res = if accept {
        conn.reply(&h, &()).await
    } else {
        conn.reply_error(&h, "org.bluez.Error.Rejected", &"not supported").await
    };
    if let Err(err) = res {
        warn!(%err, %member, "bluetooth: agent reply failed");
    }
    code
}
