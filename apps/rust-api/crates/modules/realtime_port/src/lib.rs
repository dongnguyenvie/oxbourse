//! `oxb_mod_realtime_port`: what the modules that push realtime events give the realtime module: the
//! event types and their payloads, documented on `GET /v1/realtime` so clients get generated types
//! (ENG-36, ENG-583).

#![deny(missing_docs)]
use std::borrow::Cow;

use utoipa::openapi::{Ref, RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

/// The component schemas an event registers, as utoipa collects them.
pub type Schemas = Vec<(String, RefOr<Schema>)>;

/// How an event describes its frame.
#[derive(Clone, Copy)]
enum Shape {
    /// `data` is `T`; the module builds the `{ type, data }` envelope named `Event::name`.
    Payload(fn(&mut Schemas) -> String),
    /// `T` is the module's own `{ type, data }` struct; it is the frame's schema.
    Envelope(fn(&mut Schemas) -> String),
}

/// One realtime event type.
#[derive(Clone)]
pub struct Event {
    /// The envelope `type`, e.g. `balanceChanged`.
    pub kind: &'static str,
    /// The OpenAPI component name of the envelope, e.g. `BalanceChangedEvent`.
    pub name: &'static str,
    /// When the event is sent.
    pub summary: &'static str,
    shape: Shape,
}

/// Registers `T` and what it refers to; returns the name of `T`'s component.
fn register<T: ToSchema>(out: &mut Schemas) -> String {
    T::schemas(out);
    let name = T::name().into_owned();
    out.push((name.clone(), <T as PartialSchema>::schema()));
    name
}

impl Event {
    /// An event whose `data` is `T`.
    pub fn payload<T: ToSchema>(
        kind: &'static str,
        name: &'static str,
        summary: &'static str,
    ) -> Self {
        Self {
            kind,
            name,
            summary,
            shape: Shape::Payload(register::<T>),
        }
    }

    /// An event whose whole frame is `T`, registered under `name`.
    pub fn envelope<T: ToSchema>(kind: &'static str, name: &'static str) -> Self {
        Self {
            kind,
            name,
            summary: "",
            shape: Shape::Envelope(register::<T>),
        }
    }

    /// Registers the schemas of the event in `out` and returns the `$ref` of its frame.
    pub fn register(&self, out: &mut Schemas) -> RefOr<Schema> {
        match self.shape {
            Shape::Payload(f) => {
                let data = f(out);
                out.push((self.name.to_owned(), frame(self, &data)));
            }
            Shape::Envelope(f) => {
                f(out);
            }
        }
        RefOr::Ref(Ref::from_schema_name(Cow::Borrowed(self.name)))
    }
}

/// The `{ type, data }` object of a payload event.
fn frame(e: &Event, data: &str) -> RefOr<Schema> {
    use utoipa::openapi::schema::{ObjectBuilder, SchemaType, Type};
    let kind = ObjectBuilder::new()
        .schema_type(SchemaType::Type(Type::String))
        .enum_values(Some([e.kind]))
        .build();
    let obj = ObjectBuilder::new()
        .schema_type(SchemaType::Type(Type::Object))
        .description((!e.summary.is_empty()).then(|| e.summary.to_owned()))
        .property("type", kind)
        .property("data", Ref::from_schema_name(data.to_owned()))
        .required("type")
        .required("data")
        .build();
    RefOr::T(Schema::Object(obj))
}

/// A module that pushes realtime events.
pub trait Source: Send + Sync {
    /// The event types the module pushes.
    fn realtime_events(&self) -> Vec<Event>;
}
