//! The panel the samples come from: its resources, cards and menus.

use std::time::Duration;

use activeadmin::{
    ActionResult, ActiveAdmin, Align, Block, Breadcrumb, Breakpoint, Callout, Card, CardRow,
    ChartSeries, CheckboxOption, CustomAction, CustomFilter, Dashboard, DatePickerOptions,
    Discreet, DiscreetLink, Field, FieldCard, GridCard, Language, Menu, MenuBar, MenuTarget,
    MetricFormat, Page, PageForm, Profile, Protocol, Resource, SaveDestination, Summary, Tab, Tone,
    View, Width,
};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use super::tables::{comments, gadgets, versions, views};
use crate::edit_locks::admin_locks;
use crate::pivots::memberships;
use crate::support::{admin_changes, categories, products, tags_field};

fn actions(resource: Resource) -> Resource {
    let publish = CustomAction::new("publish", "Publish", |_, _| async {
        Ok("Published".into())
    })
    .icon("check")
    .confirm()
    .description("Shows the products in the shop")
    .confirm_label("Publish now");
    let purge = CustomAction::new("purge", "Purge", |_, _| async { Ok("Purged".into()) })
        .destructive()
        .confirm_text("PURGE");
    let sync =
        CustomAction::with_context("sync", "Sync", |_| async { Ok("Synced".into()) }).standalone();
    let ask = CustomAction::with_result("ask", "Ask", |_| async {
        Ok(ActionResult::next("answer", json!({ "asked": true })))
    })
    .field(Field::text("reason").required())
    .wide()
    .closes_on_backdrop()
    .then_action("answer");
    let answer = CustomAction::with_result("answer", "Answer", |_| async {
        Ok(ActionResult::success("Answered"))
    })
    .follow_up()
    .field(Field::textarea("note"));
    resource
        .action(publish)
        .action(purge)
        .action_divider()
        .action(sync)
        .action(ask)
        .action(answer)
}

fn products() -> Resource {
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .title("name")
        .field(Field::preview())
        .field(
            Field::text("name")
                .searchable()
                .sortable()
                .copyable()
                .show_on_preview(),
        )
        .field(
            Field::number("price")
                .sortable()
                .inline_editable()
                .align(Align::Right)
                .summary(Summary::Sum)
                .summary(Summary::Avg),
        )
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")])
                .color("draft", Tone::Warning)
                .sortable()
                .filterable()
                .filterable_many()
                .facets()
                .summarizable(),
        )
        .field(
            Field::textarea("description")
                .help("What the shop shows")
                .placeholder("Describe it")
                .show_on_preview(),
        )
        .field(
            Field::belongs_to("category_id", "categories", "name")
                .filterable()
                .can_create(),
        )
        .field(Field::text("category_name").through("category_id", "name"))
        .field(
            Field::datetime("created_at")
                .label("Created")
                .readonly()
                .relative()
                .sortable(),
        )
        .field(tags_field(("product_id", "category_id")).dual_list())
        .field(
            Field::many_to_many::<memberships::Entity, memberships::ActiveModel>(
                "members",
                "categories",
                "name",
                ("product_id", "category_id"),
            )
            .with_pivot_fields([
                Field::select("role", &[("member", "Member"), ("lead", "Lead")]),
                Field::number("position"),
            ]),
        )
        .scope("drafts", "Drafts", || {
            Condition::all().add(products::Column::Status.eq("draft"))
        })
        .scope_columns("drafts", &["name", "price"])
        .count_scopes()
        .filter(
            CustomFilter::select("stock", "Stock", &[("all", "All")], |_| Condition::all())
                .icon("box"),
        )
        .filter(CustomFilter::text("like", "Name like", |_| {
            Condition::all()
        }))
        .group_by(&["status"])
        .kanban("status", |row| GridCard {
            title: row["name"].as_str().unwrap_or_default().into(),
            ..GridCard::default()
        })
        .row_tone(|_| Some(Tone::Info))
        .row_action("publish")
        .mobile_card(&["name", "price"])
        .view_type("split")
        .reorderable_columns()
        .exportable()
        .importable(&["name", "price", "status"])
        .bulk_editable(&["status"])
        .duplicable()
        .prefillable(&["name"])
        .lockable(Duration::from_secs(300))
        .autosave(Duration::from_secs(2))
        .versions(5)
        .comments(|_, _| async { true })
        .expand_row(&["description"])
        .discreet(&[
            Discreet::Id,
            Discreet::Link(DiscreetLink::new("shop", "In the shop", "/shop").icon("link")),
        ])
        .show_controls(|controls| {
            controls
                .link("Docs", "/docs")
                .group("More", |group| group.action("publish"))
        })
        .card(Card::resource_value("total", "Total", |_| async { Ok(3) }));
    actions(resource)
}

fn categories() -> Resource {
    Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
        .title("name")
        .field(Field::text("name").searchable().required())
        .field(Field::count("items", "products", "category_id"))
        .has_many_attachable("products", "category_id")
        .authorize_association(|_, _, _| async { true })
}

fn gadget_basics() -> Vec<Field> {
    vec![
        Field::text("name").searchable().sortable().autofocus(),
        Field::text("slug").derive_from("name", str::to_lowercase),
        Field::boolean("enabled").toggle().filterable(),
        Field::money("price")
            .currency("USD")
            .width(Width::Half)
            .visible_from(Breakpoint::Md),
        Field::date("day")
            .date_format("%d/%m/%Y")
            .picker_options(DatePickerOptions::default().min_date("2020-01-01"))
            .first_day_of_week(1),
        Field::time("opens_at").sortable(),
        Field::boolean_timestamp("seen_at"),
        Field::datetime("starts_at").editable(),
        Field::color_picker("tint").toggleable(),
        Field::tags("labels")
            .suggestions(&["new", "sale"])
            .only_suggestions(),
        Field::text("contact")
            .protocol(Protocol::Mailto)
            .null_values(&["N/A"])
            .tooltip("Who to ask")
            .label_help("An address")
            .help_html("<em>Optional</em>")
            .autocomplete("email")
            .hidden_by_default(),
        Field::email("email")
            .index_class("font-bold")
            .index_data("role", "contact")
            .stacked()
            .suffix_action("fill", "Fill", |_| async { Ok(json!("a@example.com")) }),
    ]
}

fn gadget_data() -> Vec<Field> {
    let checks = [CheckboxOption::new("a", "Alpha")
        .description("The first")
        .image("https://example.com/a.png")];
    vec![
        Field::json("settings"),
        Field::code("script").language(Language::Json).rows(8),
        Field::markdown("notes"),
        Field::key_value("properties")
            .key_label("Property")
            .value_label("Value")
            .add_label("Add")
            .remove_label("Remove")
            .fixed_keys(&["size"])
            .row_hint("size", "cm"),
        Field::repeater(
            "parts",
            [Field::text("name").required(), Field::number("quantity")],
        )
        .item_title("name"),
        Field::blocks("content")
            .block("heading", [Field::text("text").required()])
            .block(
                "quote",
                Block::new([Field::textarea("text")])
                    .label("Pull quote")
                    .icon("message")
                    .item_title("text"),
            ),
        Field::array_column("entries").array_columns(&[("name", "Name")]),
        Field::status("state")
            .loading(&["running"])
            .success(&["done"])
            .failed(&["broken"])
            .neutral(&["draft"]),
        Field::slider("discount", 0, 100).step(5),
        Field::slider_range("weight", 0, 1000).step(10),
        Field::stars("rating").max(5),
        Field::progress("done")
            .suffix("%")
            .bar_color(Tone::Success)
            .full_at(100)
            .steps(&[(50, "Half")]),
        Field::country("origin").filterable(),
        Field::boolean_group("permissions", &[("read", "Read")]),
        Field::checkbox_list("picks", &checks).inline_search(),
        Field::select("sizes", &[("s", "S"), ("m", "M")]).multiple(),
        Field::radio("priority", &[("low", "Low"), ("high", "High")]).color("high", Tone::Danger),
    ]
}

fn gadget_media() -> Vec<Field> {
    vec![
        Field::password("secret", |plain| Ok(plain.to_string())).revealable(),
        Field::location(("latitude", "longitude"))
            .static_map("https://maps.example.test/map?lat={lat}&lng={lng}"),
        Field::external_image("picture").image_size(64, 48, 8),
        Field::gravatar("owner").avatar_size(48),
        Field::file("attachment")
            .accept(&[".png"])
            .max_size(1_000_000)
            .image_editor()
            .aspect_ratio("4:3"),
        Field::files("photos"),
        Field::rich_text("story"),
        Field::area("outline").area_tiles("https://tiles.example.test/{z}/{x}/{y}.png", "Map"),
        Field::text("headline").translatable(&["en", "vi"]),
        Field::belongs_to_any(
            ("subject_type", "subject_id"),
            &[("products", "name"), ("categories", "name")],
        ),
        Field::belongs_to("parent_id", "gadgets", "name"),
        Field::hidden("internal"),
        Field::heading("Extras").heading_html("<strong>Extras</strong>"),
        Field::computed("shout", |row| {
            json!(row["name"].as_str().map(str::to_uppercase))
        }),
        Field::record_link("shelf", "categories", |_| 1.into()).open_in_new_tab(),
    ]
}

fn gadgets() -> Resource {
    Resource::new::<gadgets::Entity, gadgets::ActiveModel>("gadgets", "Gadgets")
        .title("name")
        .group("Inventory")
        .icon("box")
        .color("#16a34a")
        .hotkey("g r")
        .description("Every kind of field")
        .empty_state("No gadgets", "Add the first one")
        .callout(
            Callout::warning("Check the stock")
                .link("Docs", "https://example.com")
                .dismissible(),
        )
        .panel("Basics", gadget_basics())
        .tab_with(
            Tab::new("Data")
                .description("Structured values")
                .lazy()
                .fields(gadget_data()),
        )
        .tab("Media", gadget_media())
        .field_card(
            FieldCard::new("Notes")
                .description("Kept apart")
                .fields([Field::textarea("story_note").virtual_input()]),
        )
        .section_nav()
        .tree("parent_id")
        .calendar("day", None)
        .timeline("day")
        .map(("latitude", "longitude"))
        .grid(|_| GridCard::default())
        .avatar("picture")
        .record_images_on_index()
        .soft_delete("deleted_at")
        .date_hierarchy("day")
        .default_sort("name")
        .per_page(5)
        .dynamic_filters()
        .defer_filters()
        .refresh_every(Duration::from_secs(30))
        .confirm_on_save()
        .after_create_go_to(View::Index)
        .after_update_go_to(SaveDestination::path("/done"))
}

fn charts(active_admin: ActiveAdmin) -> ActiveAdmin {
    let series = || vec![ChartSeries::new("Paid", vec![("Jan".into(), 3.0)])];
    active_admin
        .card(
            Card::value("orders", "Orders", |_| async { Ok(12) })
                .trend(|_| async { Ok(10.0) })
                .prefix("$")
                .suffix(" USD")
                .format(MetricFormat::Decimal { digits: 2 })
                .size(1, 1),
        )
        .card(Card::value("slow", "Slow", |_| async { Ok(1) }).lazy())
        .card(
            Card::value("fresh", "Fresh", |_| async { Ok("now") })
                .refresh_every(Duration::from_secs(60))
                .refresh_button()
                .display_header(false),
        )
        .card(Card::dashboard_value("ranged", "Ranged", |_| async {
            Ok(7)
        }))
        .card_divider("Charts")
        .card(Card::bars("bars", "Bars", |_| async {
            Ok(vec![("Draft".into(), 2.0)])
        }))
        .card(Card::line(
            "line",
            "Line",
            move |_| async move { Ok(series()) },
        ))
        .card(
            Card::stacked("stacked", "Stacked", move |_| async move { Ok(series()) })
                .color("Paid", Tone::Success),
        )
        .card(Card::donut("donut", "Donut", |_| async {
            Ok(vec![("A".into(), 1.0)])
        }))
        .card(
            Card::table("top", "Top", &[("name", "Name")], |_| async {
                Ok(vec![CardRow::new([json!("Mouse")]).record(1_i64)])
            })
            .row_links("products"),
        )
        .card(Card::list(
            "latest",
            "Latest",
            "products",
            &["name", "price"],
            3,
        ))
        .card(Card::recent_actions())
        .card(
            Card::custom("spark", "Spark", |_| async {
                Ok(json!({ "points": [1, 2] }))
            })
            .component("spark"),
        )
        .card_ranges(&[("7", "7 days"), ("30", "30 days")])
}

fn navigation(active_admin: ActiveAdmin) -> ActiveAdmin {
    let board = Dashboard::new("sales", "Sales")
        .description("What was sold")
        .group("Shop")
        .icon("chart")
        .card(Card::value("sold", "Sold", |_| async { Ok(4) }))
        .controls(|controls| {
            controls
                .refresh()
                .action("products", "sync")
                .link("Reports", "/reports")
        });
    let reports = Page::new("reports", "Reports")
        .icon("chart")
        .group("Shop")
        .breadcrumb(Breadcrumb::new("shop", "Shop", "/admin"))
        .load(|_| async { Ok(json!({ "total": 2 })) });
    let invite = Page::new("invite", "Invite")
        .authorize(|_, _| async { true })
        .form(PageForm::new(|_| async { Ok(()) }).field(Field::email("email").required()));
    let menu = Menu::new()
        .section("Shop", |section| {
            section
                .resource("products")
                .icon("box")
                .color("info")
                .hotkey("g s")
                .with(|items| items.link("All", "/admin/products", MenuTarget::Here))
                .resource("gadgets")
                .group("More", |group| group.page("reports").dashboard("sales"))
                .action("products", "sync")
                .collapsed()
        })
        .link("Docs", "https://example.com", MenuTarget::External);
    active_admin
        .dashboard(board)
        .page(reports)
        .page(invite)
        .menu(menu)
        .profile_menu(MenuBar::new().link("Account", "/account", MenuTarget::Here))
        .header_menu(
            MenuBar::new()
                .link("Help", "/help", MenuTarget::Here)
                .icon("info"),
        )
        .breadcrumbs([Breadcrumb::new("home", "Home", "/admin")])
}

pub(super) fn active_admin() -> ActiveAdmin {
    let active_admin = ActiveAdmin::new("Samples")
        .open_by_default()
        .locales(&["en", "vi"])
        .script("activeadmin.page('reports', { render() {} });")
        .resource(products())
        .resource(gadgets())
        .cluster("Catalog", [categories()])
        .home("products")
        .callout(Callout::info("Welcome"))
        .timezone("Asia/Ho_Chi_Minh")
        .date_format("%d/%m/%Y")
        .notice_timeout(Duration::from_secs(5))
        .embed_route("embed")
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .comments::<comments::Entity, comments::ActiveModel>()
        .versions::<versions::Entity, versions::ActiveModel>()
        .saved_views::<views::Entity, views::ActiveModel>()
        .locks::<admin_locks::Entity, admin_locks::ActiveModel>()
        .notifications(crate::notifications::notifications())
        .realtime()
        .user_profile(|_, _| async { Some(Profile::new("Ada Admin").avatar("/ada.png")) })
        .user_name(|_, _| async { Some("Ada Admin".to_string()) })
        .audit_log(|_, _| async { true })
        .status_page(|_, _| async { true })
        .authorize(|_, _| async { true });
    navigation(charts(active_admin))
}
