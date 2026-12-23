//! One way to put any two pieces of a panel together.

use crate::{
    ActiveAdmin, Card, CustomAction, CustomFilter, Dashboard, Field, Page, PageForm, Resource,
};

/// Something that can be attached to a `T` with its `with` method: a field to a
/// [`Resource`], a resource to an [`ActiveAdmin`].
///
/// A function from `T` to `T` is one too, which is how to name a set of
/// settings once and use it in many places, as a Rails concern does:
///
/// ```ignore
/// fn titled(resource: Resource) -> Resource {
///     resource.title("name").field(Field::text("name").searchable())
/// }
///
/// products::resource().with(titled).with(Card::value("low", "Low stock", low_stock))
/// ```
///
/// So are a tuple of parts, a `Vec` of them and an `Option` of one. Implement
/// this for a type of your own to give a part its own settings.
pub trait Part<T> {
    /// Attach this and return what it was attached to.
    fn attach(self, to: T) -> T;
}

impl<T, F: FnOnce(T) -> T> Part<T> for F {
    fn attach(self, to: T) -> T {
        self(to)
    }
}

impl<T, P: Part<T>> Part<T> for Vec<P> {
    fn attach(self, to: T) -> T {
        self.into_iter().fold(to, |to, part| part.attach(to))
    }
}

impl<T, P: Part<T>> Part<T> for Option<P> {
    fn attach(self, to: T) -> T {
        match self {
            Some(part) => part.attach(to),
            None => to,
        }
    }
}

macro_rules! tuples {
    ($(($($part:ident)+))+) => {$(
        #[allow(non_snake_case)]
        impl<T, $($part: Part<T>),+> Part<T> for ($($part,)+) {
            fn attach(self, to: T) -> T {
                let ($($part,)+) = self;
                $(let to = $part.attach(to);)+
                to
            }
        }
    )+};
}

tuples! { (A) (A B) (A B C) (A B C D) (A B C D E) (A B C D E F) (A B C D E F G) (A B C D E F G H) }

/// Which method each ready-made part goes through.
macro_rules! parts {
    ($($part:ty => $to:ty, $method:ident;)+) => {$(
        impl Part<$to> for $part {
            fn attach(self, to: $to) -> $to {
                to.$method(self)
            }
        }
    )+};
}

parts! {
    Resource => ActiveAdmin, resource;
    Card => ActiveAdmin, card;
    Dashboard => ActiveAdmin, dashboard;
    Page => ActiveAdmin, page;
    Field => Resource, field;
    Card => Resource, card;
    CustomAction => Resource, action;
    CustomFilter => Resource, filter;
    Card => Dashboard, card;
    Field => CustomAction, field;
    Field => PageForm, field;
}

#[cfg(feature = "loco")]
parts! {
    crate::Webhook => ActiveAdmin, webhook;
}

macro_rules! with {
    ($($to:ty),+) => {$(
        impl $to {
            /// Attach a [`Part`]: a ready-made piece, a function that takes
            /// this and returns it, or several of them.
            #[must_use]
            pub fn with(self, part: impl Part<Self>) -> Self {
                part.attach(self)
            }
        }
    )+};
}

with!(
    ActiveAdmin,
    Resource,
    Field,
    Dashboard,
    CustomAction,
    PageForm
);
