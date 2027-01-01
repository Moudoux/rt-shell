//! Bluetooth pairing agent (`org.bluez.Agent1`, capability "KeyboardDisplay"), on its own system-bus
//! connection so that only calls meant for it arrive on its stream. BlueZ uses the agent of the client that
//! calls `Pair`, so pairing goes through this connection too. Headphones and mice pair without a question;
//! a keyboard asks for a code to be typed on it, which the shell shows; a device with a PIN, or one that
//! shows a number to compare, makes the shell ask and the call is answered later (`answer`).

use tracing::{info, warn};
use zbus::{Connection, Message, ObjectPath, message::Type as MsgType};

use super::{BtRequest, Secret};

pub const PATH: &str = "/org/rtshell/BluetoothAgent";

/// Longest wait for a reply: `Pair` is answered only after the user has (BlueZ gives up long before this).
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(180);

pub async fn connect() -> zbus::Result<Connection> {
    zbus::connection::Builder::system().method_timeout(TIMEOUT).build().await
}

/// Before every pairing: a restarted bluetoothd has forgotten the agent. Call it from the pairing's own future, not
/// from the services loop, which a missing reply would hold up.
pub async fn register(conn: &Connection) -> zbus::Result<()> {
    let manager = zbus::Proxy::new(conn, "org.bluez", "/org/bluez", "org.bluez.AgentManager1").await?;
    let path = ObjectPath::from_static_str_unchecked(PATH);
    match manager.call::<_, _, ()>("RegisterAgent", &(path, "KeyboardDisplay")).await {
        Ok(()) => info!("bluetooth: pairing agent registered"),
        Err(zbus::Error::MethodError(name, ..)) if name.as_str() == "org.bluez.Error.AlreadyExists" => {}
        Err(err) => return Err(err),
    }
    Ok(())
}

pub fn is_ours(msg: &Message) -> bool {
    let h = msg.header();
    h.message_type() == MsgType::MethodCall && h.path().is_some_and(|p| p.as_str() == PATH)
}

/// What a call from BlueZ means for the shell.
pub enum Event {
    /// A code to show, to be typed on the device.
    Code(String),
    /// The user has to answer; the call stays open until `answer`.
    Ask(BtRequest, Message),
    /// BlueZ gave up on the open question.
    Cancelled,
}

/// Take one call from BlueZ; `pairing` is the device the user tapped.
pub async fn handle(conn: &Connection, msg: &Message, pairing: Option<&str>) -> Option<Event> {
    let h = msg.header();
    let member = h.member().map(|m| m.as_str().to_string()).unwrap_or_default();
    let body = msg.body();
    let ours = |device: &ObjectPath<'_>| Some(device.as_str()) == pairing;
    let mut event = None;
    let accept = match member.as_str() {
        "DisplayPasskey" => {
            let args = body.deserialize::<(ObjectPath<'_>, u32, u16)>().ok();
            event = args.filter(|a| ours(&a.0)).map(|a| Event::Code(format!("{:06}", a.1)));
            true
        }
        "DisplayPinCode" => {
            let args = body.deserialize::<(ObjectPath<'_>, String)>().ok();
            event = args.filter(|a| ours(&a.0)).map(|a| Event::Code(a.1));
            true
        }
        "RequestPinCode" | "RequestPasskey" => {
            if body.deserialize::<ObjectPath<'_>>().is_ok_and(|d| ours(&d)) {
                let request = if member == "RequestPinCode" { BtRequest::Pin } else { BtRequest::Passkey };
                return Some(Event::Ask(request, msg.clone()));
            }
            false
        }
        "RequestConfirmation" => {
            if let Ok((device, passkey)) = body.deserialize::<(ObjectPath<'_>, u32)>()
                && ours(&device)
            {
                return Some(Event::Ask(BtRequest::Confirm(format!("{passkey:06}")), msg.clone()));
            }
            false
        }
        "AuthorizeService" => body.deserialize::<(ObjectPath<'_>, String)>().is_ok_and(|a| ours(&a.0)),
        "RequestAuthorization" => body.deserialize::<ObjectPath<'_>>().is_ok_and(|d| ours(&d)),
        "Cancel" => {
            event = Some(Event::Cancelled);
            true
        }
        "Release" => true,
        _ => false,
    };
    let res = if accept { conn.reply(&h, &()).await } else { conn.reply_error(&h, "org.bluez.Error.Rejected", &"not supported").await };
    if let Err(err) = res {
        warn!(%err, %member, "bluetooth: agent reply failed");
    }
    event
}

/// Answer an open question: the PIN or passkey typed, anything for "the numbers match", None to refuse.
pub async fn answer(conn: &Connection, msg: &Message, request: &BtRequest, value: Option<&Secret>) {
    let h = msg.header();
    let res = match (value, request) {
        (Some(v), BtRequest::Pin) => conn.reply(&h, &v.expose()).await,
        (Some(v), BtRequest::Passkey) => match v.expose().parse::<u32>() {
            Ok(n) => conn.reply(&h, &n).await,
            Err(_) => conn.reply_error(&h, "org.bluez.Error.Rejected", &"not a number").await,
        },
        (Some(_), BtRequest::Confirm(_)) => conn.reply(&h, &()).await,
        (None, _) => conn.reply_error(&h, "org.bluez.Error.Rejected", &"refused").await,
    };
    if let Err(err) = res {
        warn!(%err, "bluetooth: agent reply failed");
    }
}
