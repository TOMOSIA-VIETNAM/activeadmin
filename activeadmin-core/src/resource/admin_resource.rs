//! A resource declared as a type, for those who like Avo's way.

use std::str::FromStr;

use sea_orm::{ActiveModelBehavior, ActiveModelTrait, EntityTrait, IntoActiveModel, TryIntoModel};
use serde::{de::DeserializeOwned, Serialize};

use super::{Field, Resource};

/// A resource as a type of its own, as Avo has one class for each. It builds an
/// ordinary [`Resource`], so everything a resource can do goes in
/// [`configure`](AdminResource::configure).
///
/// ```ignore
/// pub struct Products;
///
/// impl AdminResource for Products {
///     type Entity = products::Entity;
///     type ActiveModel = products::ActiveModel;
///     const NAME: &'static str = "products";
///     const LABEL: &'static str = "Products";
///
///     fn fields() -> Vec<Field> {
///         vec![Field::text("name").searchable(), Field::number("price")]
///     }
///
///     fn configure(resource: Resource) -> Resource {
///         resource.policy(ProductPolicy)
///     }
/// }
///
/// ActiveAdmin::new("Shop").with(Products::resource())
/// ```
pub trait AdminResource {
    type Entity: EntityTrait;
    type ActiveModel: ActiveModelTrait<Entity = Self::Entity>;
    /// The name in URLs.
    const NAME: &'static str;
    /// The name in the interface.
    const LABEL: &'static str;

    /// Its fields, in order.
    fn fields() -> Vec<Field>;

    /// Everything else: permissions, actions, scopes, hooks.
    #[must_use]
    fn configure(resource: Resource) -> Resource {
        resource
    }

    /// The resource, to give to [`ActiveAdmin::resource`](crate::ActiveAdmin::resource).
    #[must_use]
    fn resource() -> Resource
    where
        <Self::Entity as EntityTrait>::Column: FromStr,
        <Self::Entity as EntityTrait>::Model:
            Serialize + DeserializeOwned + IntoActiveModel<Self::ActiveModel> + Send + Sync,
        Self::ActiveModel: ActiveModelBehavior
            + TryIntoModel<<Self::Entity as EntityTrait>::Model>
            + Send
            + 'static,
    {
        let resource = Resource::new::<Self::Entity, Self::ActiveModel>(Self::NAME, Self::LABEL);
        Self::configure(resource.with(Self::fields()))
    }
}
