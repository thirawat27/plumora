//! D-Bus for threads that wait for their answers. `zbus` itself only has calls that wait together with others.

use std::num::NonZeroUsize;
use std::pin::Pin;
use std::time::Duration;
use zbus::export::futures_core::Stream;
use zbus::export::serde::Serialize;
use zbus::export::serde::de::DeserializeOwned;
use zbus::fdo::{self, RequestNameFlags};
use zbus::message::Header;
use zbus::names::{BusName, ErrorName, InterfaceName, MemberName, OwnedUniqueName, WellKnownName};
use zbus::object_server::Interface;
use zbus::proxy::{CacheProperties, MethodFlags};
use zbus::wire::DynamicDeserialize;
use zbus::{DBusError, DynamicType, Error, Message, MessageStream, ObjectPath, OwnedMatchRule, Result, Type};
use zbus::{block_on, connection};

/// A connection. Its copies are the same one.
#[derive(Clone, Debug)]
pub struct Connection(zbus::Connection);

impl Connection {
    pub fn session() -> Result<Self> {
        Builder::session().build()
    }

    pub fn system() -> Result<Self> {
        Builder::system().build()
    }

    pub fn unique_name(&self) -> Option<&OwnedUniqueName> {
        self.0.unique_name()
    }

    pub fn send(&self, message: &Message) -> Result<()> {
        block_on(self.0.send(message))
    }

    /// Calls something, and waits for the answer.
    pub fn call_method<'a, D, P, I, M>(
        &self,
        service: Option<D>,
        path: P,
        interface: Option<I>,
        method: M,
        body: &(impl Serialize + DynamicType),
    ) -> Result<Message>
    where
        D: TryInto<BusName<'a>, Error: Into<Error>>,
        P: TryInto<ObjectPath<'a>, Error: Into<Error>>,
        I: TryInto<InterfaceName<'a>, Error: Into<Error>>,
        M: TryInto<MemberName<'a>, Error: Into<Error>>,
    {
        block_on(self.0.call_method(service, path, interface, method, body))
    }

    pub fn emit_signal<'a, D, P, I, M>(
        &self,
        to: Option<D>,
        path: P,
        interface: I,
        signal: M,
        body: &(impl Serialize + DynamicType),
    ) -> Result<()>
    where
        D: TryInto<BusName<'a>, Error: Into<Error>>,
        P: TryInto<ObjectPath<'a>, Error: Into<Error>>,
        I: TryInto<InterfaceName<'a>, Error: Into<Error>>,
        M: TryInto<MemberName<'a>, Error: Into<Error>>,
    {
        block_on(self.0.emit_signal(to, path, interface, signal, body))
    }

    pub fn reply(&self, call: &Header, body: &(impl Serialize + DynamicType)) -> Result<()> {
        block_on(self.0.reply(call, body))
    }

    pub fn reply_error<'a, E>(
        &self,
        call: &Header,
        name: E,
        body: &(impl Serialize + DynamicType),
    ) -> Result<()>
    where
        E: TryInto<ErrorName<'a>, Error: Into<Error>>,
    {
        block_on(self.0.reply_error(call, name, body))
    }

    pub fn request_name_with_flags<'a, N>(&self, name: N, flags: RequestNameFlags) -> Result<()>
    where
        N: TryInto<WellKnownName<'a>, Error: Into<Error>>,
    {
        block_on(self.0.request_name_with_flags(name, flags)).map(drop)
    }

    /// Tells the bus which signals are wanted here.
    pub fn add_match_rule(&self, rule: zbus::MatchRule) -> Result<()> {
        Ok(block_on(async { fdo::DBusProxy::new(&self.0).await?.add_match_rule(rule).await })?)
    }

    pub fn name_has_owner(&self, name: &str) -> bool {
        let Ok(name) = BusName::try_from(name) else { return false };
        block_on(async { fdo::DBusProxy::new(&self.0).await?.name_has_owner(name).await }).unwrap_or(false)
    }

    /// Whoever comes to the bus, gets a name or goes.
    pub fn owner_changes(&self) -> Result<impl Iterator<Item = fdo::NameOwnerChanged> + use<>> {
        let changes = async { fdo::DBusProxy::new(&self.0).await?.receive_name_owner_changed().await };
        Ok(Waiting(block_on(changes)?))
    }

    pub fn close(self) -> Result<()> {
        block_on(self.0.close())
    }
}

/// Makes a connection. What is wrong with it is said in the end.
pub struct Builder(connection::Builder<'static>);

impl Builder {
    pub fn session() -> Self {
        Self(connection::Builder::session())
    }

    pub fn system() -> Self {
        Self(connection::Builder::system())
    }

    /// So long an answer may take.
    pub fn method_timeout(self, most: Duration) -> Self {
        Self(self.0.method_timeout(most))
    }

    pub fn max_queued(self, most: NonZeroUsize) -> Self {
        Self(self.0.max_queued(most))
    }

    pub fn serve_at(self, path: &'static str, what: impl Interface) -> Self {
        Self(self.0.serve_at(path, what))
    }

    pub fn build(self) -> Result<Connection> {
        block_on(self.0.build()).map(Connection)
    }
}

/// One object of a service. Its properties are asked for every time.
pub struct Proxy(zbus::Proxy<'static>);

impl Proxy {
    pub fn new(bus: &Connection, service: &str, path: &str, interface: &str) -> Result<Self> {
        let proxy = zbus::proxy::Builder::<zbus::Proxy>::new(&bus.0)
            .destination(service.to_string())
            .path(path.to_string())
            .interface(interface.to_string())
            .cache_properties(CacheProperties::No);
        block_on(proxy.build()).map(Self)
    }

    pub fn get_property<T: DeserializeOwned + Type>(&self, name: &str) -> Result<T> {
        block_on(self.0.get_property(name))
    }

    pub fn call<R>(&self, method: &str, body: &(impl Serialize + DynamicType)) -> Result<R>
    where
        R: for<'d> DynamicDeserialize<'d>,
    {
        block_on(self.0.call(method, body))
    }

    pub fn call_with_flags<R>(
        &self,
        method: &str,
        flags: MethodFlags,
        body: &(impl Serialize + DynamicType),
    ) -> Result<Option<R>>
    where
        R: for<'d> DynamicDeserialize<'d>,
    {
        block_on(self.0.call_with_flags(method, flags, body))
    }

    /// A signal of this object, each time from now on.
    pub fn signals(&self, name: &'static str) -> Result<impl Iterator<Item = Message> + use<>> {
        block_on(self.0.receive_signal(name)).map(Waiting)
    }
}

/// Waits for what comes next.
struct Waiting<S>(S);

impl<S: Stream + Unpin> Iterator for Waiting<S> {
    type Item = S::Item;

    fn next(&mut self) -> Option<S::Item> {
        block_on(std::future::poll_fn(|context| Pin::new(&mut self.0).poll_next(context)))
    }
}

/// All messages that come from now on, until the connection ends.
pub struct MessageIterator(Waiting<MessageStream>);

impl MessageIterator {
    /// Only those that a rule wants. The bus hears of it.
    pub fn for_match_rule<R>(rule: R, bus: &Connection, most: NonZeroUsize) -> Result<Self>
    where
        R: TryInto<OwnedMatchRule, Error: Into<Error>>,
    {
        block_on(MessageStream::for_match_rule(rule, &bus.0, Some(most))).map(|stream| Self(Waiting(stream)))
    }
}

impl From<&Connection> for MessageIterator {
    fn from(bus: &Connection) -> Self {
        Self(Waiting(MessageStream::from(&bus.0)))
    }
}

impl Iterator for MessageIterator {
    type Item = Result<Message>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

/// The name of an error with which somebody has answered, and what there is to say about it. `None` if nobody has
/// answered. `zbus` keeps those that belong to D-Bus itself apart from all others.
pub fn refusal(error: &Error) -> Option<(String, Option<String>)> {
    match error {
        Error::MethodError(name, text, _) => Some((name.to_string(), text.clone())),
        Error::FDO(error) => match &**error {
            fdo::Error::ZBus(error) => refusal(error),
            error => Some((error.name().to_string(), error.description().map(str::to_string))),
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_has_its_name_whoever_it_belongs_to() {
        let call = Message::method_call("/", "X").build(&()).unwrap();
        let of = |name: &'static str| {
            let answer = Message::error(&call.header(), name).build(&("why",)).unwrap();
            refusal(&Error::from(answer))
        };
        for name in ["org.freedesktop.DBus.Error.ServiceUnknown", "org.example.Error.Busy"] {
            assert_eq!(of(name), Some((name.to_string(), Some("why".to_string()))));
        }
        let late = std::io::Error::from(std::io::ErrorKind::TimedOut);
        assert_eq!(refusal(&late.into()), None);
    }
}
