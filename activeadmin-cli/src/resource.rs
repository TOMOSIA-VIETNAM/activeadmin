use syn::{ext::IdentExt, UseTree};

use crate::{
    entity::{self, Column},
    history, locks,
    project::Project,
    saved_views,
    scaffold::Words,
    versions, webhooks,
};

const ENTITIES: &str = "src/models/_entities";

/// Columns that shouldn't appear in an admin form unless asked for.
const SECRET: [&str; 4] = ["password", "token", "secret", "api_key"];

/// How a generated file declares its resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A function that builds it.
    Builder,
    /// A type that implements `AdminResource`: `--struct`.
    Type,
}

/// What `cargo activeadmin resource` was asked for.
#[derive(Debug, PartialEq, Eq)]
pub struct Options<'a> {
    /// The table to write, or every one of them.
    pub name: Option<&'a str>,
    pub force: bool,
    pub form: Form,
}

/// The arguments after `resource`, the flags in any order: a name or `--all`.
pub fn options<'a>(args: &[&'a str]) -> Option<Options<'a>> {
    let (mut name, mut all, mut force, mut form) = (None, false, false, Form::Builder);
    for &arg in args {
        match arg {
            "--all" => all = true,
            "--force" => force = true,
            "--struct" => form = Form::Type,
            _ if arg.starts_with('-') || name.is_some() => return None,
            _ => name = Some(arg),
        }
    }
    (all != name.is_some()).then_some(Options { name, force, form })
}

pub fn run(project: &Project, name: &str, force: bool, form: Form) -> Result<(), String> {
    if !project.has("src/admin/mod.rs") {
        return Err("Run `cargo activeadmin install` first.".to_string());
    }
    let table = find_table(project, name)?;
    let file = format!("src/admin/{table}.rs");
    if project.has(&file) && !force {
        return Err(format!("{file} already exists. Use --force to replace it."));
    }
    let columns = entity::columns(&project.read(&format!("{ENTITIES}/{table}.rs"))?)?;
    if !usable(&columns) {
        return Err(format!(
            "`{table}` needs an integer, UUID or string `id` column, or a composite \
             primary key of such columns."
        ));
    }

    let admin = project.read("src/admin/mod.rs")?;
    let Some(freed) = make_room(&admin, &table, &siblings(project, &table)?) else {
        return Err(Words::current().t("name_taken", &[("table", &table)]));
    };

    let generated = generate(
        &table,
        &columns,
        &Links::default(),
        closes_unruled(&admin),
        form,
        |column| target_of(project, column),
    );
    let registry = register(&freed, &table);

    write(project, &file, &generated.code, force)?;
    let by_hand = registry.is_none();
    let registry = registry.unwrap_or(freed);
    if registry != admin {
        project.update("src/admin/mod.rs", &registry)?;
        project.format("src/admin/mod.rs");
    }
    if by_hand {
        println!(
            "\nAdd these to src/admin/mod.rs yourself:\n  mod {table};\n  .resource({table}::resource())"
        );
    }
    for note in generated.notes {
        println!("  note    {note}");
    }
    println!("\nDone. Restart the server and open /admin.");
    Ok(())
}

fn write(project: &Project, file: &str, code: &str, force: bool) -> Result<(), String> {
    if force && project.has(file) {
        project.update(file, code)?;
    } else {
        project.create(file, code)?;
    }
    project.format(file);
    Ok(())
}

/// What the tables of the app are, as far as the panel is concerned.
struct Table {
    name: String,
    columns: Vec<Column>,
}

/// A join table, and each side as its column and the table it points to.
type Join = (String, (String, String), (String, String));

/// Every table that has a model, except the panel's own and the ones that
/// only join two others.
struct Schema {
    resources: Vec<Table>,
    /// `(join table, one side's column and table, the other's)`.
    joins: Vec<Join>,
    notes: Vec<String>,
}

/// The tables the panel keeps for itself, and the migrations'.
const OWN: [&str; 6] = [
    "seaql_migrations",
    "admin_comments",
    "admin_notifications",
    "admin_mfa",
    "admin_roles",
    webhooks::TABLE,
];

/// The models the panel's own commands generate. Loco names each table after
/// its model, in the plural.
const GENERATED: [&str; 4] = [
    history::MODEL[0],
    locks::MODEL[0],
    versions::MODEL[0],
    saved_views::MODEL[0],
];

/// Whether the panel keeps this table for itself.
fn is_own(table: &str) -> bool {
    OWN.contains(&table)
        || table
            .strip_suffix('s')
            .is_some_and(|model| GENERATED.contains(&model))
}

fn display_of(columns: &[Column]) -> Option<String> {
    ["name", "title", "email"]
        .into_iter()
        .find(|d| columns.iter().any(|c| c.name == *d))
        .map(str::to_string)
}

/// Read every entity of the app.
fn read_schema(project: &Project, words: &Words) -> Result<Schema, String> {
    let dir = project.root.join(ENTITIES);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{ENTITIES}: {e}"))?
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            let table = name.strip_suffix(".rs")?.to_string();
            (table != "mod" && table != "prelude" && !is_own(&table)).then_some(table)
        })
        .collect();
    names.sort();
    // The sign-in table: the people who may be let in are for the app to say.
    let mut notes = Vec::new();
    if let Some(at) = names.iter().position(|n| n == "users") {
        names.remove(at);
        notes.push(words.t("users_left", &[]));
    }
    let mut all = Vec::new();
    for name in &names {
        match entity::columns(&project.read(&format!("{ENTITIES}/{name}.rs"))?) {
            Ok(columns) => all.push(Table {
                name: name.clone(),
                columns,
            }),
            Err(error) => notes.push(words.t("unreadable", &[("table", name), ("error", &error)])),
        }
    }
    let known: Vec<String> = all.iter().map(|t| t.name.clone()).collect();
    let owner_of = |column: &str| -> Option<String> {
        let stem = column.strip_suffix("_id")?;
        plurals(stem).into_iter().find(|t| known.contains(t))
    };
    let mut resources = Vec::new();
    let mut joins = Vec::new();
    for table in all {
        // Two keys to two other tables, and nothing else but bookkeeping.
        let own: Vec<&Column> = table
            .columns
            .iter()
            .filter(|c| !matches!(c.name.as_str(), "id" | "created_at" | "updated_at"))
            .collect();
        let sides: Vec<(String, String)> = own
            .iter()
            .filter(|c| is_key(&c.ty))
            .filter_map(|c| Some((c.name.clone(), owner_of(&c.name)?)))
            .collect();
        if own.len() == 2
            && sides.len() == 2
            && sides[0].1 != sides[1].1
            && sides[0].1 != table.name
            && sides[1].1 != table.name
        {
            joins.push((table.name.clone(), sides[0].clone(), sides[1].clone()));
        } else {
            resources.push(table);
        }
    }
    Ok(Schema {
        resources,
        joins,
        notes,
    })
}

/// Whether a table can be a resource: by its `id`, or by a composite key.
fn usable(columns: &[Column]) -> bool {
    columns
        .iter()
        .any(|c| c.name == "id" && is_id(&c.ty) && !c.nullable)
        || composite_key(columns).is_some()
}

/// The columns of the composite key of a table with no `id`, if the panel
/// takes them. Nothing can point at such a table with one column.
fn composite_key(columns: &[Column]) -> Option<Vec<&str>> {
    let key: Vec<&Column> = columns.iter().filter(|c| c.primary_key).collect();
    let taken = key.len() > 1
        && key.iter().all(|c| is_id(&c.ty) && !c.nullable)
        && !columns.iter().any(|c| c.name == "id");
    taken.then(|| key.iter().map(|c| c.name.as_str()).collect())
}

/// The table `column` points to, among `tables`.
fn points_to(tables: &[&Table], table: &Table, column: &Column) -> Option<String> {
    let stem = column.name.strip_suffix("_id")?;
    if !is_key(&column.ty) {
        return None;
    }
    let target = plurals(stem)
        .into_iter()
        .find(|t| tables.iter().any(|o| o.name == *t))?;
    let keyed = tables
        .iter()
        .any(|o| o.name == target && composite_key(&o.columns).is_some());
    (target != table.name && !keyed).then_some(target)
}

/// The tables in the order they can be written in: each after those it points to.
fn in_order<'a>(tables: &[&'a Table]) -> (Vec<&'a Table>, Vec<(String, String)>) {
    let mut done: Vec<&Table> = Vec::new();
    let mut left: Vec<&Table> = tables.to_vec();
    // Pointers given up on, to break a cycle.
    let mut cut = Vec::new();
    while !left.is_empty() {
        let ready = left.iter().position(|table| {
            table.columns.iter().all(|c| {
                points_to(tables, table, c).is_none_or(|target| {
                    done.iter().any(|d| d.name == target)
                        || cut.contains(&(table.name.clone(), c.name.clone()))
                })
            })
        });
        match ready {
            Some(at) => done.push(left.remove(at)),
            None => {
                // A cycle: the first that is left gives up its pointers to what is left.
                let table = left[0];
                for c in &table.columns {
                    if points_to(tables, table, c).is_some_and(|t| left.iter().any(|l| l.name == t))
                    {
                        cut.push((table.name.clone(), c.name.clone()));
                    }
                }
            }
        }
    }
    (done, cut)
}

/// Whether the resource for `child` will have a `belongs_to` on `column`: a
/// file that is kept may not, and a name already taken gets no file.
fn will_belong(
    project: &Project,
    child: &Table,
    column: &str,
    parent: &str,
    force: bool,
) -> Result<bool, String> {
    let file = format!("src/admin/{}.rs", child.name);
    if project.has(&file) && !force {
        let code: String = project.read(&file)?.split_whitespace().collect();
        return Ok(code.contains(&format!("belongs_to(\"{column}\",\"{parent}\"")));
    }
    let admin = project.read("src/admin/mod.rs")?;
    let others = siblings(project, &child.name)?;
    Ok(make_room(&admin, &child.name, &others).is_some())
}

pub fn run_all(project: &Project, force: bool, form: Form) -> Result<(), String> {
    let words = Words::current();
    if !project.has("src/admin/mod.rs") {
        return Err(words.t("install_first", &[]));
    }
    let schema = read_schema(project, &words)?;
    let (usable_tables, unusable): (Vec<&Table>, Vec<&Table>) =
        schema.resources.iter().partition(|t| usable(&t.columns));
    if usable_tables.is_empty() {
        return Err(words.t("all_none", &[("dir", ENTITIES)]));
    }
    let mut notes = schema.notes.clone();
    for table in unusable {
        notes.push(words.t("no_id", &[("table", &table.name)]));
    }
    let (order, cut) = in_order(&usable_tables);
    let by_name = |name: &str| usable_tables.iter().copied().find(|t| t.name == name);

    let (mut made, mut skipped) = (0, 0);
    let mut joined = std::collections::HashSet::new();
    let mut seen: Vec<&Table> = Vec::new();
    for table in &order {
        // What points here, and what joins this to something.
        let mut links = Links::default();
        for other in &usable_tables {
            for column in &other.columns {
                let reaches = points_to(&usable_tables, other, column).as_deref()
                    == Some(&table.name)
                    && !cut.contains(&(other.name.clone(), column.name.clone()))
                    && display_of(&table.columns).is_some();
                if reaches && will_belong(project, other, &column.name, &table.name, force)? {
                    links
                        .has_many
                        .push((other.name.clone(), column.name.clone()));
                }
            }
        }
        for (join, a, b) in &schema.joins {
            for ((own, here), (other, there)) in [(a, b), (b, a)] {
                if *here != table.name {
                    continue;
                }
                let keyed = |t: &Table| composite_key(&t.columns).is_some();
                if keyed(table) || by_name(there).is_some_and(keyed) {
                    notes.push(words.t("join_composite", &[("table", join), ("target", there)]));
                    continue;
                }
                match by_name(there).and_then(|t| display_of(&t.columns)) {
                    Some(display) => links.many_to_many.push(ManyToMany {
                        join: join.clone(),
                        target: there.clone(),
                        display,
                        own: own.clone(),
                        other: other.clone(),
                    }),
                    None => {
                        notes.push(words.t("join_skipped", &[("table", join), ("target", there)]))
                    }
                }
            }
        }
        let target = |column: &str| {
            let stem = column.strip_suffix("_id")?;
            let found = plurals(stem)
                .into_iter()
                .find(|t| seen.iter().any(|s| s.name == *t))?;
            let found_table = by_name(&found)?;
            if composite_key(&found_table.columns).is_some() {
                return None;
            }
            let display = display_of(&found_table.columns)?;
            (!cut.contains(&(table.name.clone(), column.to_string()))).then_some((found, display))
        };
        let admin = project.read("src/admin/mod.rs")?;
        let others = siblings(project, &table.name)?;
        let Some(freed) = make_room(&admin, &table.name, &others) else {
            notes.push(words.t("name_taken", &[("table", &table.name)]));
            continue;
        };
        let ruled = closes_unruled(&admin);
        let generated = generate(&table.name, &table.columns, &links, ruled, form, target);
        notes.extend(
            generated
                .notes
                .iter()
                .map(|n| format!("{}: {n}", table.name)),
        );
        let file = format!("src/admin/{}.rs", table.name);
        if !project.has(&file) || force {
            joined.extend(links.many_to_many.iter().map(|link| link.join.clone()));
        }
        if project.has(&file) && !force {
            notes.push(words.t("skipped", &[("file", &file)]));
            skipped += 1;
        } else {
            write(project, &file, &generated.code, force)?;
            made += 1;
        }
        let registry = register(&freed, &table.name);
        if registry.is_none() {
            notes.push(words.t("register_by_hand", &[("table", &table.name)]));
        }
        let registry = registry.unwrap_or(freed);
        if registry != admin {
            project.update("src/admin/mod.rs", &registry)?;
            project.format("src/admin/mod.rs");
        }
        seen.push(table);
    }
    for (join, a, b) in schema
        .joins
        .iter()
        .filter(|(join, ..)| joined.contains(join))
    {
        notes.push(words.t("join", &[("table", join), ("a", &a.1), ("b", &b.1)]));
    }
    for (table, column) in &cut {
        notes.push(words.t("cycle", &[("table", table), ("column", column)]));
    }
    for note in notes {
        println!("  note    {note}");
    }
    println!(
        "\n{}",
        words.t(
            "all_done",
            &[
                ("made", &made.to_string()),
                ("skipped", &skipped.to_string())
            ]
        )
    );
    Ok(())
}

/// Accept `product` or `products`, `category` or `categories`.
fn find_table(project: &Project, name: &str) -> Result<String, String> {
    let name = name.to_lowercase();
    plurals(&name)
        .into_iter()
        .find(|t| project.has(&format!("{ENTITIES}/{t}.rs")))
        .ok_or_else(|| {
            format!(
                "No model for `{name}` in {ENTITIES}/.\n\
                 Create it first: cargo loco generate model {name} title:string!"
            )
        })
}

/// The name itself, then its likely plurals.
fn plurals(name: &str) -> Vec<String> {
    let mut all = vec![name.to_string()];
    if let Some(stem) = name.strip_suffix('y') {
        all.push(format!("{stem}ies"));
    }
    all.push(format!("{name}s"));
    all.push(format!("{name}es"));
    all
}

/// For `category_id`: the registered resource it points to, and the column to
/// show for it.
fn target_of(project: &Project, column: &str) -> Option<(String, String)> {
    let stem = column.strip_suffix("_id")?;
    let table = plurals(stem)
        .into_iter()
        .find(|t| project.has(&format!("src/admin/{t}.rs")))?;
    let source = project.read(&format!("{ENTITIES}/{table}.rs")).ok()?;
    let columns = entity::columns(&source).ok()?;
    if composite_key(&columns).is_some() {
        return None;
    }
    let display = ["name", "title", "email"]
        .into_iter()
        .find(|d| columns.iter().any(|c| c.name == *d))?;
    Some((table, display.to_string()))
}

struct Generated {
    code: String,
    notes: Vec<String>,
}

/// What a generated resource says about the others, found from the whole
/// schema: `--all` fills it in.
#[derive(Default)]
struct Links {
    /// `(table, column)`: tables with a column pointing here.
    has_many: Vec<(String, String)>,
    many_to_many: Vec<ManyToMany>,
}

/// A table joining this one to `target`.
struct ManyToMany {
    join: String,
    target: String,
    display: String,
    /// The join table's column pointing here, and the one pointing to the target.
    own: String,
    other: String,
}

fn generate(
    table: &str,
    columns: &[Column],
    links: &Links,
    // Whether the panel closes a resource that has no rule.
    ruled: bool,
    form: Form,
    target: impl Fn(&str) -> Option<(String, String)>,
) -> Generated {
    let mut fields = Vec::new();
    let mut notes = Vec::new();
    let mut searchable = false;
    let in_key = composite_key(columns).unwrap_or_default();
    // Timestamps go last.
    let mut timestamps = Vec::new();

    for column in columns {
        let name = column.name.as_str();
        // A string id is the user's to type. Others are the database's to give.
        if name == "id" && column.ty == "String" {
            fields.push("Field::text(\"id\")".to_string());
        }
        if name == "id" || name == "updated_at" {
            continue;
        }
        let ty = column.ty.rsplit("::").next().unwrap_or_default();
        // `api_key_id` names a record of `api_keys`, not a key.
        let to_record = is_key(ty) && target(name).is_some();
        if !to_record && SECRET.iter().any(|s| name.contains(s)) {
            let fill = if in_key.contains(&name) {
                ". It is part of the key, so fill it in with `before_save`"
            } else {
                ""
            };
            notes.push(format!("left out `{name}`: it looks secret{fill}"));
            continue;
        }

        let field = if ty.starts_with("DateTime") {
            // Read-only unless made editable; when a row was made isn't typed.
            let editable = if name == "created_at" {
                ""
            } else {
                ".editable()"
            };
            timestamps.push(format!("Field::datetime(\"{name}\").sortable(){editable}"));
            continue;
        } else if ty == "String" && column.long_text {
            format!("Field::textarea(\"{name}\")")
        } else if ty == "Date" || ty == "NaiveDate" {
            format!("Field::date(\"{name}\").sortable()")
        } else if ty == "Time" || ty == "NaiveTime" {
            format!("Field::time(\"{name}\").sortable()")
        } else if ty == "Json" {
            format!("Field::json(\"{name}\")")
        } else if ty == "String" && name == "email" {
            searchable = true;
            format!("Field::email(\"{name}\").searchable().sortable()")
        } else if ty == "String" {
            let extra = if searchable {
                ""
            } else {
                ".searchable().sortable()"
            };
            searchable = true;
            format!("Field::text(\"{name}\"){extra}")
        } else if ty == "bool" {
            format!("Field::boolean(\"{name}\").filterable()")
        } else if let (true, Some((resource, display))) = (is_key(ty), target(name)) {
            format!("Field::belongs_to(\"{name}\", \"{resource}\", \"{display}\").filterable()")
        } else if is_integer(ty) || ty == "f32" || ty == "f64" {
            if name.ends_with("_id") {
                notes.push(format!(
                    "`{name}` is a plain number; for a dropdown, add its table as a resource \
                     and use Field::belongs_to"
                ));
            }
            format!("Field::number(\"{name}\").sortable()")
        } else if ty == "Uuid" && in_key.contains(&name) {
            // Without a field, nobody could create a record.
            format!("Field::text(\"{name}\")")
        } else {
            notes.push(format!(
                "left out `{name}`: {} isn't supported yet",
                column.ty
            ));
            continue;
        };
        fields.push(field);
    }
    fields.extend(timestamps);
    for link in &links.many_to_many {
        let ManyToMany {
            join,
            target,
            display,
            own,
            other,
        } = link;
        fields.push(format!(
            "Field::many_to_many::<{join}::Entity, {join}::ActiveModel>(\"{target}\", \"{target}\", \"{display}\", (\"{own}\", \"{other}\"))"
        ));
    }

    let key = composite_key(columns).map_or_else(String::new, |key| {
        let names: Vec<String> = key.iter().map(|name| format!("\"{name}\"")).collect();
        let names = names.join(", ");
        // Tuples are taken up to four columns, an array beyond that.
        if key.len() > 4 {
            format!("        .primary_key([{names}])\n")
        } else {
            format!("        .primary_key(({names}))\n")
        }
    });
    let has_many: String = links
        .has_many
        .iter()
        .map(|(child, column)| format!("        .has_many(\"{child}\", \"{column}\")\n"))
        .collect();
    let label = humanize(table);
    let joins: String = links
        .many_to_many
        .iter()
        .map(|l| format!("use crate::models::_entities::{};\n", l.join))
        .collect();
    let rule = if ruled {
        "        // Everyone let into the panel may do everything here: narrow it as needed.\n        \
         .authorize(|_, _, _| async { true })\n"
    } else {
        ""
    };
    let code = match form {
        Form::Builder => {
            let fields: String = fields
                .iter()
                .map(|f| format!("        .field({f})\n"))
                .collect();
            format!(
                "use activeadmin::{{Field, Resource}};

{joins}use crate::models::_entities::{table}::{{ActiveModel, Entity}};

pub fn resource() -> Resource {{
    Resource::new::<Entity, ActiveModel>(\"{table}\", \"{label}\")
{rule}{key}{fields}{has_many}}}
"
            )
        }
        Form::Type => {
            let name = type_name(table, &links.many_to_many);
            let fields: String = fields
                .iter()
                .map(|f| format!("            {f},\n"))
                .collect();
            // What isn't a field, one level deeper than in a builder.
            let rest: String = format!("{rule}{key}{has_many}")
                .lines()
                .map(|line| format!("    {line}\n"))
                .collect();
            let configure = if rest.is_empty() {
                rest
            } else {
                format!(
                    "
    fn configure(resource: Resource) -> Resource {{
        resource
{rest}    }}
"
                )
            };
            format!(
                "use activeadmin::{{AdminResource, Field, Resource}};

{joins}use crate::models::_entities::{table}::{{ActiveModel, Entity}};

pub struct {name};

impl AdminResource for {name} {{
    type Entity = Entity;
    type ActiveModel = ActiveModel;
    const NAME: &'static str = \"{table}\";
    const LABEL: &'static str = \"{label}\";

    fn fields() -> Vec<Field> {{
        vec![
{fields}        ]
    }}
{configure}}}

pub fn resource() -> Resource {{
    {name}::resource()
}}
"
            )
        }
    };
    Generated { code, notes }
}

/// `order_items` -> `OrderItems`, with `Admin` added to a name the generated
/// file already uses.
fn type_name(table: &str, joins: &[ManyToMany]) -> String {
    let name: String = table.split('_').map(humanize).collect();
    let used = [
        "ActiveModel",
        "AdminResource",
        "Entity",
        "Field",
        "Resource",
        "Vec",
    ];
    if used.contains(&name.as_str()) || joins.iter().any(|j| j.join == name) {
        format!("{name}Admin")
    } else {
        name
    }
}

/// Whether an `id` column of this type can be a resource's.
fn is_id(ty: &str) -> bool {
    is_key(ty) || ty == "String"
}

/// Whether a column of this type can be taken for one pointing at an id.
fn is_key(ty: &str) -> bool {
    is_integer(ty) || ty.rsplit("::").next() == Some("Uuid")
}

fn is_integer(ty: &str) -> bool {
    matches!(
        ty,
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64"
    )
}

/// `created_at` -> `Created at`
pub(crate) fn humanize(name: &str) -> String {
    let spaced = name.replace('_', " ");
    let mut chars = spaced.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Whether the panel refuses resources that have no `authorize` rule: unless it
/// says otherwise, or leaves it to roles.
fn closes_unruled(admin: &str) -> bool {
    !admin
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .any(|line| line.contains(".open_by_default()") || line.contains(".roles::<"))
}

/// The other files of the admin module, which can see what `mod.rs` imports.
fn siblings(project: &Project, table: &str) -> Result<Vec<String>, String> {
    let dir = project.root.join("src/admin");
    let own = format!("{table}.rs");
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("src/admin: {e}"))? {
        let name = entry.map_err(|e| format!("src/admin: {e}"))?.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.ends_with(".rs") && name != "mod.rs" && name != own {
            all.push(project.read(&format!("src/admin/{name}"))?);
        }
    }
    Ok(all)
}

/// The names a `use` brings into scope.
fn imported(tree: &UseTree, parent: Option<&syn::Ident>, names: &mut Vec<String>) {
    match tree {
        UseTree::Path(path) => imported(&path.tree, Some(&path.ident), names),
        UseTree::Name(name) if name.ident == "self" => {
            names.extend(parent.map(|p| p.unraw().to_string()));
        }
        UseTree::Name(name) => names.push(name.ident.unraw().to_string()),
        UseTree::Rename(rename) => names.push(rename.rename.unraw().to_string()),
        UseTree::Group(group) => {
            for tree in &group.items {
                imported(tree, parent, names);
            }
        }
        UseTree::Glob(_) => {}
    }
}

/// The admin module with nothing imported as `table`, so that `mod table;` can
/// be added: `use crate::models::users;` is renamed to `user_model`, along with
/// what uses it. `None` if that can't be done for sure.
fn make_room(admin: &str, table: &str, others: &[String]) -> Option<String> {
    // A file that doesn't parse is left to the compiler.
    let Ok(file) = syn::parse_file(admin) else {
        return Some(admin.to_string());
    };
    let mut names = Vec::new();
    for item in &file.items {
        if let syn::Item::Use(item) = item {
            imported(&item.tree, None, &mut names);
        }
    }
    let taken = names.iter().filter(|name| *name == table).count();
    if taken == 0 {
        return Some(admin.to_string());
    }
    let alias = match table {
        "users" => "user_model".to_string(),
        _ => format!("{table}_model"),
    };
    let ending = format!("::{table};");
    let plain = |line: &&str| {
        line.starts_with("use ") && line.trim_end().ends_with(&ending) && !line.contains('{')
    };
    let line = admin.lines().find(plain)?;
    // Paths that reach the import from elsewhere would be left behind.
    let reached = |source: &String, from: &str| source.contains(&format!("{from}::{table}"));
    let elsewhere = reached(&admin.to_string(), "self")
        || reached(&admin.to_string(), "super")
        || reached(&admin.to_string(), "admin")
        || others.iter().any(|other| {
            reached(other, "super")
                || reached(other, "admin")
                || (other.contains(table)
                    && ["super::*", "super::{", "admin::{"]
                        .iter()
                        .any(|glob| other.contains(glob)))
        });
    if taken > 1 || admin.contains(&alias) || elsewhere {
        return None;
    }
    let renamed = format!("{} as {alias};", line.trim_end().trim_end_matches(';'));
    let admin = admin.replacen(line, &renamed, 1);

    let path = format!("{table}::");
    let mut out = String::new();
    let mut done = 0;
    for (at, _) in admin.match_indices(&path) {
        let part_of_another = admin[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':');
        // `users::resource()` is the resource's module, not the model.
        if part_of_another || admin[at + path.len()..].starts_with("resource()") {
            continue;
        }
        out.push_str(&admin[done..at]);
        out.push_str(&alias);
        out.push_str("::");
        done = at + path.len();
    }
    out.push_str(&admin[done..]);
    Some(out)
}

/// Add `mod x;` and `.resource(x::resource())` to the admin module, unless it
/// already declares `mod x;`. `None` if it no longer has the shape `install`
/// gave it.
fn register(admin: &str, table: &str) -> Option<String> {
    let declared = format!("mod {table};");
    if admin.lines().any(|line| {
        let line = line.trim();
        line == declared || line.strip_prefix("pub ") == Some(declared.as_str())
    }) {
        return Some(admin.to_string());
    }
    // rustfmt may have put the whole chain on one line, so don't rely on
    // line breaks. It re-wraps the result afterwards.
    let at = panel_authorize(admin)?;
    let with_resource = format!(
        "{}.resource({table}::resource())\n        {}",
        &admin[..at],
        &admin[at..]
    );
    // Join the other `mod` lines, or start the block before the first `use`.
    let (at, gap) = match with_resource.find("\nmod ") {
        Some(at) => (at + 1, "\n"),
        None => (with_resource.find("\nuse ")? + 1, "\n\n"),
    };
    Some(format!(
        "{}mod {table};{gap}{}",
        &with_resource[..at],
        &with_resource[at..]
    ))
}

/// Where `.authorize(` is called on the panel itself: outside comments and
/// strings, and not inside the brackets of a resource declared in the chain.
fn panel_authorize(admin: &str) -> Option<usize> {
    let bytes = admin.as_bytes();
    let (mut at, mut depth) = (0, 0i32);
    // The depth the chain starts at, once `ActiveAdmin::new` has been seen.
    let mut chain = None;
    while at < bytes.len() {
        let rest = &bytes[at..];
        if rest.starts_with(b"//") {
            at += rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            let end = rest.windows(2).skip(2).position(|two| two == b"*/");
            at += end.map_or(rest.len(), |end| end + 4);
        } else if rest[0] == b'"' {
            let mut end = 1;
            while end < rest.len() && rest[end] != b'"' {
                end += if rest[end] == b'\\' { 2 } else { 1 };
            }
            at += end + 1;
        } else if rest.starts_with(b"'\"'") {
            at += 3;
        } else {
            if rest.starts_with(b"ActiveAdmin::new(") {
                chain = Some(depth);
            } else if rest.starts_with(b".authorize(") && chain == Some(depth) {
                return Some(at);
            }
            match rest[0] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                _ => {}
            }
            at += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_panels_own_authorize() {
        let admin = "// .authorize(old)\nfn a() {\n    ActiveAdmin::new(\"A ( .authorize(\")\n        \
                     .resource(Resource::new().authorize(rule))\n        /* .authorize( */\n        \
                     .authorize(is_admin)\n}\n";
        let at = panel_authorize(admin).unwrap();
        assert!(admin[at..].starts_with(".authorize(is_admin)"));
        assert!(panel_authorize("// ActiveAdmin::new(\"A\").authorize(x)\n").is_none());
    }

    const ENTITY: &str = r#"
        pub struct Model {
            pub created_at: DateTimeWithTimeZone,
            pub updated_at: DateTimeWithTimeZone,
            #[sea_orm(primary_key)]
            pub id: i64,
            pub name: String,
            pub price: i64,
            #[sea_orm(column_type = "Text", nullable)]
            pub description: Option<String>,
            pub in_stock: bool,
            pub category_id: Option<i64>,
            pub reset_token: Option<String>,
            pub data: Option<Json>,
            pub born_on: Option<Date>,
            pub opens_at: Option<Time>,
            pub email: String,
            pub photo: Option<Vec<u8>>,
        }
    "#;

    #[test]
    fn guesses_fields_from_column_types() {
        let columns = entity::columns(ENTITY).unwrap();
        let out = generate(
            "products",
            &columns,
            &Links::default(),
            false,
            Form::Builder,
            |c| (c == "category_id").then(|| ("categories".into(), "name".into())),
        );
        for expected in [
            r#"Field::text("name").searchable().sortable()"#,
            r#"Field::number("price").sortable()"#,
            r#"Field::textarea("description"))"#,
            r#"Field::boolean("in_stock").filterable()"#,
            r#"Field::belongs_to("category_id", "categories", "name").filterable()"#,
            r#"Field::datetime("created_at").sortable()"#,
            r#"Field::json("data")"#,
            r#"Field::date("born_on").sortable()"#,
            r#"Field::time("opens_at").sortable()"#,
            r#"Field::email("email").searchable().sortable()"#,
        ] {
            assert!(out.code.contains(expected), "{expected}\n{}", out.code);
        }
        for absent in ["updated_at", "reset_token", "\"photo\"", "\"id\""] {
            assert!(!out.code.contains(absent), "{absent}");
        }
        assert_eq!(out.notes.len(), 2);
        assert!(out
            .notes
            .iter()
            .any(|n| n.contains("`photo`") && n.contains("Vec<u8>")));
        syn::parse_file(&out.code).unwrap();
    }

    /// The panel's developer tools suggest these same lines for a column no
    /// field declares: `src/resource/developer.rs` has the list too.
    #[test]
    fn writes_the_lines_the_developer_tools_suggest() {
        let columns = entity::columns(
            r#"
            pub struct Model {
                pub id: i64,
                pub name: String,
                pub sku: String,
                pub email: String,
                #[sea_orm(column_type = "Text")]
                pub notes: String,
                pub born_on: Date,
                pub at: Time,
                pub seen_at: DateTimeWithTimeZone,
                pub meta: Json,
                pub active: bool,
                pub stock: i32,
                pub ratio: f64,
                pub category_id: i64,
                pub api_key: String,
                pub price: Decimal,
            }
        "#,
        )
        .unwrap();
        let out = generate(
            "products",
            &columns,
            &Links::default(),
            false,
            Form::Builder,
            |c| (c == "category_id").then(|| ("categories".into(), "name".into())),
        );
        for line in [
            r#"Field::text("name").searchable().sortable()"#,
            r#"Field::text("sku")"#,
            r#"Field::email("email").searchable().sortable()"#,
            r#"Field::textarea("notes")"#,
            r#"Field::date("born_on").sortable()"#,
            r#"Field::time("at").sortable()"#,
            r#"Field::datetime("seen_at").sortable().editable()"#,
            r#"Field::json("meta")"#,
            r#"Field::boolean("active").filterable()"#,
            r#"Field::number("stock").sortable()"#,
            r#"Field::number("ratio").sortable()"#,
            r#"Field::belongs_to("category_id", "categories", "name").filterable()"#,
        ] {
            let line = format!(".field({line})\n");
            assert!(out.code.contains(&line), "{line}\n{}", out.code);
        }
        assert!(!out.code.contains("api_key") && !out.code.contains("price"));
    }

    #[test]
    fn a_uuid_can_point_to_another_table() {
        let entity = r#"
            pub struct Model {
                pub id: Uuid,
                pub title: String,
                pub author_id: Option<Uuid>,
            }
        "#;
        let columns = entity::columns(entity).unwrap();
        let out = generate(
            "posts",
            &columns,
            &Links::default(),
            false,
            Form::Builder,
            |c| (c == "author_id").then(|| ("authors".into(), "name".into())),
        );
        let expected = r#"Field::belongs_to("author_id", "authors", "name").filterable()"#;
        assert!(out.code.contains(expected), "{}", out.code);
    }

    #[test]
    fn names_a_composite_key_and_points_nothing_at_it() {
        let source = entity_source(&[
            ("*order_id", "i64"),
            ("*line_no", "i32"),
            ("note", "String"),
        ]);
        let columns = entity::columns(&source).unwrap();
        assert!(usable(&columns));
        let code = generate(
            "order_items",
            &columns,
            &Links::default(),
            false,
            Form::Builder,
            |_| None,
        )
        .code;
        assert!(
            code.contains(r#".primary_key(("order_id", "line_no"))"#),
            "{code}"
        );
        assert!(code.contains(r#"Field::number("line_no")"#), "{code}");
        let stock = entity::columns(&entity_source(&[("*sku", "String"), ("*batch", "Uuid")]));
        let code = generate(
            "stock",
            &stock.unwrap(),
            &Links::default(),
            false,
            Form::Builder,
            |_| None,
        )
        .code;
        assert!(code.contains(r#".primary_key(("sku", "batch"))"#), "{code}");
        assert!(code.contains(r#"Field::text("batch")"#), "{code}");
        let table = |name: &str, columns: &[(&str, &str)]| Table {
            name: name.into(),
            columns: entity::columns(&entity_source(columns)).unwrap(),
        };
        let items = table("items", &[("*a", "i64"), ("*b", "i64")]);
        let notes = table("notes", &[("id", "i64"), ("item_id", "i64")]);
        let tables = [&items, &notes];
        assert_eq!(points_to(&tables, &notes, &notes.columns[1]), None);
    }

    #[test]
    fn registers_resources_one_after_another() {
        // Both as `install` writes it, and as rustfmt leaves it.
        for chain in [
            "ActiveAdmin::new(\"A\")\n        .authorize(is_admin)",
            "ActiveAdmin::new(\"A\").authorize(is_admin)",
        ] {
            let admin = format!(
                "//! Admin.\n\nuse x;\n\nfn active_admin() -> ActiveAdmin {{\n    {chain}\n}}\n"
            );
            let once = register(&admin, "products").unwrap();
            let twice = register(&once, "categories").unwrap();
            assert!(twice.contains("\nmod categories;\nmod products;\n\nuse x;"));
            let position = |needle| twice.find(needle).unwrap();
            assert!(
                position(".resource(products::resource())")
                    < position(".resource(categories::resource())")
            );
            assert!(position(".resource(categories::resource())") < position(".authorize"));
            syn::parse_file(&twice).unwrap();
        }
    }

    fn entity_source(columns: &[(&str, &str)]) -> String {
        let fields: String = columns
            .iter()
            .map(|(name, ty)| {
                // `*` marks a column of a composite key.
                let (name, key) = match name.strip_prefix('*') {
                    Some(name) => (name, "#[sea_orm(primary_key, auto_increment = false)] "),
                    None if *name == "id" => (*name, "#[sea_orm(primary_key)] "),
                    None => (*name, ""),
                };
                format!("    {key}pub {name}: {ty},\n")
            })
            .collect();
        format!("pub struct Model {{\n{fields}}}\n")
    }

    /// An app with these tables, and an admin that `install` would have made.
    fn app(name: &str, tables: &[(&str, &[(&str, &str)])]) -> Project {
        let root =
            std::env::temp_dir().join(format!("activeadmin-all-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src/models/_entities")).unwrap();
        std::fs::create_dir_all(root.join("src/admin")).unwrap();
        for (table, columns) in tables {
            std::fs::write(
                root.join(format!("src/models/_entities/{table}.rs")),
                entity_source(columns),
            )
            .unwrap();
        }
        std::fs::write(root.join("src/models/_entities/mod.rs"), "pub mod x;").unwrap();
        std::fs::write(
            root.join("src/admin/mod.rs"),
            "//! Admin.\n\nuse x;\n\npub fn active_admin() -> ActiveAdmin {\n    ActiveAdmin::new(\"A\")\n        .authorize(is_admin)\n}\n",
        )
        .unwrap();
        Project { root }
    }

    const SHOP: &[(&str, &[(&str, &str)])] = &[
        (
            "products",
            &[
                ("id", "i64"),
                ("name", "String"),
                ("category_id", "Option<i64>"),
            ],
        ),
        ("categories", &[("id", "i64"), ("name", "String")]),
        ("tags", &[("id", "i64"), ("title", "String")]),
        ("product_tags", &[("product_id", "i64"), ("tag_id", "i64")]),
        (
            "comments",
            &[("id", "i64"), ("body", "String"), ("product_id", "i64")],
        ),
        ("admin_changes", &[("id", "i64"), ("action", "String")]),
    ];

    #[test]
    fn writes_every_table_after_those_it_points_to_with_its_relations() {
        let project = app("shop", SHOP);
        run_all(&project, false, Form::Builder).unwrap();
        let read = |t: &str| project.read(&format!("src/admin/{t}.rs")).unwrap();
        // Each is Rust.
        for table in ["products", "categories", "tags", "comments"] {
            syn::parse_file(&read(table)).unwrap();
        }
        let products = read("products");
        assert!(
            products.contains(r#"Field::belongs_to("category_id", "categories", "name")"#),
            "{products}"
        );
        assert!(
            products.contains(r#".has_many("comments", "product_id")"#),
            "{products}"
        );
        assert!(
            products.contains("many_to_many::<") && products.contains("product_tags::ActiveModel"),
            "{products}"
        );
        assert!(
            products.contains(r#""tags", "tags", "title", ("product_id", "tag_id")"#),
            "{products}"
        );
        assert!(read("categories").contains(r#".has_many("products", "category_id")"#));
        assert!(read("tags").contains(r#"("tag_id", "product_id")"#));
        // The join table and the panel's own are not resources.
        assert!(!project.has("src/admin/product_tags.rs"));
        assert!(!project.has("src/admin/admin_changes.rs"));
        let admin = project.read("src/admin/mod.rs").unwrap();
        for table in ["products", "categories", "tags", "comments"] {
            assert!(admin.contains(&format!("mod {table};")), "{admin}");
            assert!(
                admin.contains(&format!(".resource({table}::resource())")),
                "{admin}"
            );
        }
        syn::parse_file(&admin).unwrap();
        let _ = std::fs::remove_dir_all(&project.root);
    }

    #[test]
    fn leaves_edited_files_alone_unless_forced_and_registers_once() {
        let project = app("force", SHOP);
        run_all(&project, false, Form::Builder).unwrap();
        let edited = "// mine\n";
        project.update("src/admin/tags.rs", edited).unwrap();
        run_all(&project, false, Form::Builder).unwrap();
        assert_eq!(project.read("src/admin/tags.rs").unwrap(), edited);
        let admin = project.read("src/admin/mod.rs").unwrap();
        assert_eq!(admin.matches("mod tags;").count(), 1, "{admin}");
        assert_eq!(
            admin.matches(".resource(tags::resource())").count(),
            1,
            "{admin}"
        );
        run_all(&project, true, Form::Builder).unwrap();
        assert!(project
            .read("src/admin/tags.rs")
            .unwrap()
            .contains("Resource::new"));
        assert!(run(&project, "tag", false, Form::Builder)
            .unwrap_err()
            .contains("--force"));
        let _ = std::fs::remove_dir_all(&project.root);
    }

    #[test]
    fn forcing_one_resource_again_registers_it_once() {
        let project = app("force-one", SHOP);
        run(&project, "products", false, Form::Builder).unwrap();
        run(&project, "products", true, Form::Builder).unwrap();
        let admin = project.read("src/admin/mod.rs").unwrap();
        assert_eq!(admin.matches("mod products;").count(), 1, "{admin}");
        assert_eq!(
            admin.matches(".resource(products::resource())").count(),
            1,
            "{admin}"
        );
        syn::parse_file(&admin).unwrap();
        let _ = std::fs::remove_dir_all(&project.root);
    }

    #[test]
    fn all_leaves_out_the_tables_the_panels_commands_create() {
        let mut tables = SHOP.to_vec();
        let internal: &[(&str, &[(&str, &str)])] = &[
            ("admin_locks", &[("id", "i64"), ("resource", "String")]),
            ("admin_versions", &[("id", "i64"), ("resource", "String")]),
            ("admin_views", &[("id", "i64"), ("name", "String")]),
            ("admin_mfa", &[("id", "i64"), ("secret", "String")]),
            ("admin_roles", &[("id", "i64"), ("name", "String")]),
            (
                "admin_webhook_deliveries",
                &[("id", "i64"), ("url", "String")],
            ),
        ];
        tables.extend_from_slice(internal);
        let project = app("own", &tables);
        run_all(&project, false, Form::Builder).unwrap();
        for (table, _) in internal.iter().chain(&[("admin_changes", &[][..])]) {
            assert!(!project.has(&format!("src/admin/{table}.rs")), "{table}");
        }
        assert!(project.has("src/admin/products.rs"));
        let _ = std::fs::remove_dir_all(&project.root);
    }

    #[test]
    fn registering_is_idempotent_and_matches_whole_names() {
        let admin = "//! Admin.\n\nmod admin_products;\n\nuse x;\n\nfn active_admin() -> ActiveAdmin {\n    ActiveAdmin::new(\"A\").authorize(is_admin)\n}\n";
        let once = register(admin, "products").unwrap();
        assert!(once.contains("\nmod products;\n"), "{once}");
        assert_eq!(register(&once, "products").unwrap(), once);
    }

    const INSTALLED: &str = "use activeadmin::{ActiveAdmin, Context};\n\nuse crate::models::users;\n\npub fn active_admin() -> ActiveAdmin {\n    ActiveAdmin::new(\"A\")\n        .authorize(is_admin)\n}\n\nasync fn is_admin(ctx: Context, pid: String) -> bool {\n    users::Model::find_by_pid(&ctx.db, &pid).await.is_ok()\n}\n";

    #[test]
    fn renames_an_import_that_would_clash_with_the_module() {
        let freed = make_room(INSTALLED, "users", &[]).unwrap();
        let out = register(&freed, "users").unwrap();
        assert!(
            out.contains("use crate::models::users as user_model;"),
            "{out}"
        );
        assert!(out.contains("user_model::Model::find_by_pid"), "{out}");
        assert!(out.contains(".resource(users::resource())"), "{out}");
        assert!(out.contains("\nmod users;\n"), "{out}");
        syn::parse_file(&out).unwrap();
        assert_eq!(make_room(&out, "users", &[]).unwrap(), out);
        // An app already broken by both lines is repaired.
        let broken = register(INSTALLED, "users").unwrap();
        assert_eq!(make_room(&broken, "users", &[]).unwrap(), out);
        assert_eq!(make_room(INSTALLED, "products", &[]).unwrap(), INSTALLED);
    }

    #[test]
    fn refuses_a_clash_it_cannot_be_sure_of() {
        let grouped = INSTALLED.replace("models::users;", "models::{users, posts};");
        assert_eq!(make_room(&grouped, "users", &[]), None);
        let other = "use super::users::Model;".to_string();
        assert_eq!(make_room(INSTALLED, "users", &[other]), None);
    }

    #[test]
    fn a_resource_is_given_a_rule_unless_the_panel_needs_none() {
        let project = app("rule", SHOP);
        run(&project, "tags", false, Form::Builder).unwrap();
        let code = project.read("src/admin/tags.rs").unwrap();
        assert!(code.contains("|_, _, _| async { true })"), "{code}");
        syn::parse_file(&code).unwrap();
        run_all(&project, true, Form::Builder).unwrap();
        let code = project.read("src/admin/products.rs").unwrap();
        assert!(code.contains("|_, _, _| async { true })"), "{code}");
        for without in [".open_by_default()", ".roles::<Entity, ActiveModel>()"] {
            assert!(!closes_unruled(&format!(
                "ActiveAdmin::new(\"A\")\n    {without}"
            )));
        }
        assert!(closes_unruled(
            "ActiveAdmin::new(\"A\")\n    // .open_by_default()"
        ));
        let _ = std::fs::remove_dir_all(&project.root);
    }

    #[test]
    fn tables_that_point_at_each_other_still_get_written() {
        let project = app(
            "cycle",
            &[
                (
                    "authors",
                    &[
                        ("id", "i64"),
                        ("name", "String"),
                        ("favorite_id", "Option<i64>"),
                    ],
                ),
                (
                    "favorites",
                    &[("id", "i64"), ("name", "String"), ("author_id", "i64")],
                ),
                (
                    "nodes",
                    &[
                        ("id", "i64"),
                        ("name", "String"),
                        ("node_id", "Option<i64>"),
                    ],
                ),
            ],
        );
        run_all(&project, false, Form::Builder).unwrap();
        for table in ["authors", "favorites", "nodes"] {
            syn::parse_file(&project.read(&format!("src/admin/{table}.rs")).unwrap()).unwrap();
        }
        // One side of the loop is a dropdown; the other a plain number.
        let both = format!(
            "{}{}",
            project.read("src/admin/authors.rs").unwrap(),
            project.read("src/admin/favorites.rs").unwrap()
        );
        assert_eq!(both.matches("belongs_to").count(), 1, "{both}");
        // A table that points at itself can't use a dropdown for it.
        assert!(!project
            .read("src/admin/nodes.rs")
            .unwrap()
            .contains("belongs_to"));
        let _ = std::fs::remove_dir_all(&project.root);
    }

    #[test]
    fn writes_a_builder_unless_asked_for_a_type() {
        let columns =
            entity::columns(&entity_source(&[("id", "i64"), ("name", "String")])).unwrap();
        let links = Links {
            has_many: vec![("comments".into(), "product_id".into())],
            ..Links::default()
        };
        let code = generate("products", &columns, &links, false, Form::Builder, |_| None).code;
        assert_eq!(
            code,
            r#"use activeadmin::{Field, Resource};

use crate::models::_entities::products::{ActiveModel, Entity};

pub fn resource() -> Resource {
    Resource::new::<Entity, ActiveModel>("products", "Products")
        .field(Field::text("name").searchable().sortable())
        .has_many("comments", "product_id")
}
"#
        );
    }

    /// The field expressions of a generated file, in either form.
    fn field_lines(code: &str) -> Vec<&str> {
        code.lines()
            .map(str::trim)
            .filter_map(|line| {
                line.strip_prefix(".field(")
                    .and_then(|f| f.strip_suffix(')'))
                    .or_else(|| line.strip_suffix(',').filter(|f| f.starts_with("Field::")))
            })
            .collect()
    }

    #[test]
    fn declares_a_type_with_the_same_fields_and_the_rest_in_configure() {
        let columns = entity::columns(&entity_source(&[
            ("*order_id", "i64"),
            ("*line_no", "i32"),
            ("created_at", "DateTime"),
            ("name", "String"),
        ]))
        .unwrap();
        let links = Links {
            has_many: vec![("comments".into(), "item_id".into())],
            many_to_many: vec![ManyToMany {
                join: "item_tags".into(),
                target: "tags".into(),
                display: "title".into(),
                own: "item_id".into(),
                other: "tag_id".into(),
            }],
        };
        let make = |form| generate("order_items", &columns, &links, true, form, |_| None).code;
        let (builder, typed) = (make(Form::Builder), make(Form::Type));
        assert_eq!(field_lines(&typed), field_lines(&builder), "{typed}");
        assert_eq!(field_lines(&typed).len(), 5, "{typed}");
        for expected in [
            "use activeadmin::{AdminResource, Field, Resource};",
            "use crate::models::_entities::item_tags;",
            "pub struct OrderItems;\n",
            "impl AdminResource for OrderItems {",
            "const NAME: &'static str = \"order_items\";",
            "const LABEL: &'static str = \"Order items\";",
            "pub fn resource() -> Resource {\n    OrderItems::resource()\n}",
        ] {
            assert!(typed.contains(expected), "{expected}\n{typed}");
        }
        let at = |needle| typed.find(needle).unwrap();
        assert!(at("fn configure") < at(".authorize("), "{typed}");
        assert!(at(".authorize(") < at(".primary_key("), "{typed}");
        assert!(at(".primary_key(") < at(".has_many("), "{typed}");
        syn::parse_file(&typed).unwrap();
    }

    #[test]
    fn a_type_with_only_fields_has_no_configure() {
        let columns =
            entity::columns(&entity_source(&[("id", "i64"), ("name", "String")])).unwrap();
        let code = generate(
            "products",
            &columns,
            &Links::default(),
            false,
            Form::Type,
            |_| None,
        )
        .code;
        assert!(!code.contains("configure"), "{code}");
        assert!(
            code.ends_with(
                "    }\n}\n\npub fn resource() -> Resource {\n    Products::resource()\n}\n"
            ),
            "{code}"
        );
        syn::parse_file(&code).unwrap();
    }

    #[test]
    fn names_a_type_after_its_table_but_not_after_an_import() {
        assert_eq!(type_name("order_items", &[]), "OrderItems");
        for (table, name) in [
            ("entity", "EntityAdmin"),
            ("active_model", "ActiveModelAdmin"),
            ("field", "FieldAdmin"),
            ("resource", "ResourceAdmin"),
            ("admin_resource", "AdminResourceAdmin"),
            ("vec", "VecAdmin"),
        ] {
            assert_eq!(type_name(table, &[]), name);
        }
    }

    #[test]
    fn writes_types_where_asked_and_registers_them_the_same_way() {
        let project = app("types", SHOP);
        run(&project, "tags", false, Form::Type).unwrap();
        run_all(&project, false, Form::Type).unwrap();
        let admin = project.read("src/admin/mod.rs").unwrap();
        for table in ["products", "categories", "tags", "comments"] {
            let code = project.read(&format!("src/admin/{table}.rs")).unwrap();
            syn::parse_file(&code).unwrap();
            assert!(code.contains("impl AdminResource for "), "{code}");
            assert!(
                admin.contains(&format!(".resource({table}::resource())")),
                "{admin}"
            );
        }
        let _ = std::fs::remove_dir_all(&project.root);
    }

    #[test]
    fn takes_the_flags_of_resource_in_any_order() {
        let one = Some(Options {
            name: Some("product"),
            force: true,
            form: Form::Type,
        });
        assert_eq!(options(&["product", "--struct", "--force"]), one);
        assert_eq!(options(&["--force", "--struct", "product"]), one);
        assert_eq!(
            options(&["--struct", "--all"]),
            Some(Options {
                name: None,
                force: false,
                form: Form::Type,
            })
        );
        for wrong in [
            &[][..],
            &["--struct"],
            &["product", "--all"],
            &["a", "b"],
            &["product", "--type"],
        ] {
            assert_eq!(options(wrong), None, "{wrong:?}");
        }
    }
}
