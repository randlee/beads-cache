//! Wire schemas generated from bd 1.4.2 OpenAPI.
#![allow(
    missing_docs,
    reason = "upstream generated wire fields and prototype wrapper"
)]

/// A request property that distinguishes omission, explicit null, and a value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Patch<T> {
    /// Do not send this member.
    Absent,
    /// Send a JSON null. The server may refuse it for a non-nullable property.
    Clear,
    /// Send the given value, including empty containers.
    Set(T),
}
#[allow(
    clippy::derivable_impls,
    reason = "the manual implementation does not require T: Default"
)]
impl<T> Default for Patch<T> {
    fn default() -> Self {
        Self::Absent
    }
}
impl<T> Patch<T> {
    /// Whether the field is absent from the request.
    #[must_use]
    pub fn is_absent(&self) -> bool {
        matches!(self, Self::Absent)
    }
}
impl<T: serde::Serialize> serde::Serialize for Patch<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Absent => Err(serde::ser::Error::custom(
                "absent patch must be omitted by its enclosing field",
            )),
            Self::Clear => serializer.serialize_none(),
            Self::Set(value) => value.serialize(serializer),
        }
    }
}
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Patch<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Option::<T>::deserialize(deserializer).map(|value| value.map_or(Self::Clear, Self::Set))
    }
}

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::unwrap_used, reason = "typify generated source includes validated static regexes")]
mod generated;
pub use generated::*;
