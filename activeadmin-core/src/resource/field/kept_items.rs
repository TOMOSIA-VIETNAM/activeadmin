//! Which stored item each item sent for a list stands for, so that what is
//! `readonly` in it keeps the value it had.
//!
//! Items have no id, so they are told apart by what the user can't change:
//! the values of their read-only fields, those of the lists inside included.
//! A stored item is taken once. Everything is looked up by key, so a long list
//! takes no more time for each item than a short one.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    fmt::Write as _,
    hash::Hash,
};

use serde_json::{Map, Value};

use super::{blocks::reference, utc, validation::is_blank};
use crate::resource::{Field, Kind};

/// How a value is written when its key is absent, and when it's blank. Neither
/// can be the JSON of a value that isn't.
const MISSING: &str = "~";
const BLANK: &str = "null";

/// What became of the items sent, each known by where it is in memory.
#[derive(Default)]
pub(super) struct Pairs<'a> {
    stored: HashMap<*const Value, &'a Value>,
    strangers: HashSet<*const Value>,
}

/// What the read-only fields of an item being checked are held to.
#[derive(Clone, Copy)]
pub(super) enum Held<'a> {
    /// The item is new: they take their defaults.
    New,
    /// It's nothing that was stored, though it says it was.
    Stranger,
    /// The fields of the stored item it stands for.
    Stored(&'a Map<String, Value>),
}

impl<'a> Pairs<'a> {
    /// The pairs for the list `field`, at every level. Without `stored`, for a
    /// new record, the items the app declared as the default are what's stored.
    pub(super) fn of(field: &'a Field, sent: Option<&'a Value>, stored: Option<&'a Value>) -> Self {
        let mut pairs = Self::default();
        if field.has_kept_items() {
            let held = stored.or(field.default.as_ref());
            pairs.pair_lists(field, &placed(0, sent), &placed(0, held));
        }
        if stored.is_none() {
            pairs.strangers.clear();
        }
        pairs
    }

    /// The stored item that `sent` stands for.
    pub(super) fn stored(&self, sent: &Value) -> Option<&'a Value> {
        self.stored.get(&std::ptr::from_ref(sent)).copied()
    }

    /// What the read-only fields of `sent`, an item of `list`, are held to.
    pub(super) fn held(&self, list: &Field, sent: &Value) -> Held<'a> {
        if self.strangers.contains(&std::ptr::from_ref(sent)) {
            return Held::Stranger;
        }
        self.stored(sent)
            .and_then(|item| fields_of(list, item))
            .map_or(Held::New, Held::Stored)
    }

    fn pair_lists(&mut self, list: &'a Field, sent: &[Placed<'a>], stored: &[Placed<'a>]) {
        if list.kind != Kind::Blocks {
            self.pair_items(list, list, sent, stored);
            return;
        }
        let taken = self.restore(list, sent, stored);
        for block in &list.look.list.fields {
            let of_block = |placed: &Placed<'a>| {
                list.block_of(placed.item)
                    .is_some_and(|found| found.key == block.key)
            };
            let sent: Vec<_> = sent
                .iter()
                .copied()
                .filter(|item| of_block(item) && !is_whole(list, item.item))
                .collect();
            let stored: Vec<_> = stored
                .iter()
                .zip(&taken)
                .filter(|(item, taken)| !**taken && of_block(item))
                .map(|(item, _)| *item)
                .collect();
            self.pair_items(list, block, &sent, &stored);
        }
    }

    /// Find the stored blocks that are sent back whole: any of them by its
    /// reference, else only one whose type is no longer declared. Says which
    /// were taken; what is inside those can't be taken again.
    fn restore(&mut self, list: &Field, sent: &[Placed<'a>], stored: &[Placed<'a>]) -> Vec<bool> {
        let mut taken = vec![false; stored.len()];
        if !sent.iter().any(|sent| is_whole(list, sent.item)) {
            return taken;
        }
        let mut by_reference: HashMap<String, VecDeque<usize>> = HashMap::new();
        let mut in_full: HashMap<String, VecDeque<usize>> = HashMap::new();
        for (n, Placed { item, .. }) in stored.iter().enumerate() {
            by_reference
                .entry(reference(item))
                .or_default()
                .push_back(n);
            if !list.declares(item) {
                in_full.entry(whole(item)).or_default().push_back(n);
            }
        }
        for sent in sent.iter().filter(|sent| is_whole(list, sent.item)) {
            let alike = match sent.item.get("ref") {
                Some(shown) => shown.as_str().and_then(|shown| by_reference.get_mut(shown)),
                None => in_full.get_mut(&whole(sent.item)),
            };
            let Some(alike) = alike else {
                continue;
            };
            while let Some(n) = alike.pop_front() {
                if !taken[n] {
                    taken[n] = true;
                    self.stored
                        .insert(std::ptr::from_ref(sent.item), stored[n].item);
                    break;
                }
            }
        }
        taken
    }

    /// Pair items made of the fields of `group`: the repeater `list` itself, or
    /// one block of it.
    fn pair_items(
        &mut self,
        list: &Field,
        group: &'a Field,
        sent: &[Placed<'a>],
        stored: &[Placed<'a>],
    ) {
        let (kept, inner) = group.kept_parts();
        if kept.is_empty() && inner.is_empty() {
            return;
        }
        let read = |items: &[Placed<'a>]| -> Vec<Marks> {
            items
                .iter()
                .map(|item| Marks::of(&kept, &inner, fields_of(list, item.item)))
                .collect()
        };
        let (said, had) = (read(sent), read(stored));
        let mut claims = Claims {
            found: vec![None; sent.len()],
            taken: vec![false; stored.len()],
        };
        // The surest first, for all the items at once, so that none takes what
        // another has a better claim to.
        claims.pair_by(
            |s| (sent[s].list, sent[s].at, &said[s].deep),
            |n| (stored[n].list, stored[n].at, &had[n].deep),
        );
        claims.pair_by(
            |s| (sent[s].list, &said[s].deep),
            |n| (stored[n].list, &had[n].deep),
        );
        claims.pair_by(
            |s| (sent[s].list, sent[s].at, &said[s].key),
            |n| (stored[n].list, stored[n].at, &had[n].key),
        );
        claims.pair_by(
            |s| (sent[s].list, &said[s].key),
            |n| (stored[n].list, &had[n].key),
        );
        if !kept.is_empty() {
            // Moved from another item's list, or that item wasn't recognised.
            claims.pair_by(|s| &said[s].key, |n| &had[n].key);
            self.settle(
                &kept,
                (sent, said.as_slice()),
                (stored, had.as_slice()),
                &mut claims,
            );
        }
        for (s, n) in claims.found.iter().enumerate() {
            if let Some(n) = n {
                self.stored
                    .insert(std::ptr::from_ref(sent[s].item), stored[*n].item);
            }
        }
        // A list inside is looked for in the stored item first. That of a new
        // item starts from its default. Even numbers are the lists of stored
        // items, odd ones those of new items.
        for part in inner {
            let mut held = Vec::new();
            for (n, item) in stored.iter().enumerate() {
                held.extend(placed(2 * n, inner_list(part, fields_of(list, item.item))));
            }
            let mut given = Vec::new();
            for (s, item) in sent.iter().enumerate() {
                let own = match claims.found[s] {
                    Some(n) => 2 * n,
                    None => {
                        held.extend(placed(2 * s + 1, part.default.as_ref()));
                        2 * s + 1
                    }
                };
                given.extend(placed(own, inner_list(part, fields_of(list, item.item))));
            }
            self.pair_lists(part, &given, &held);
        }
    }

    /// Decide about the items whose read-only values are those of no stored
    /// item still free. One in the place of a stored item is that item, with
    /// values left out or made up; but not a new item or a copy.
    fn settle(
        &mut self,
        kept: &[&Field],
        (sent, said): (&[Placed<'a>], &[Marks]),
        (stored, had): (&[Placed<'a>], &[Marks]),
        claims: &mut Claims,
    ) {
        let places: HashMap<(usize, usize), usize> = stored
            .iter()
            .enumerate()
            .map(|(n, item)| ((item.list, item.at), n))
            .collect();
        let known: HashSet<&str> = had.iter().map(|marks| marks.key.as_str()).collect();
        for (s, item) in sent.iter().enumerate() {
            if claims.found[s].is_some() {
                continue;
            }
            let marks = &said[s];
            let there = places
                .get(&(item.list, item.at))
                .copied()
                .filter(|n| !claims.taken[*n]);
            let agrees = there.is_some_and(|n| {
                let mut both = marks.own.iter().zip(&had[n].own);
                both.all(|(said, had)| said == MISSING || said == had)
            });
            let new = kept
                .iter()
                .zip(&marks.own)
                .all(|(part, mark)| is_untouched(part, mark));
            let made_up = !new && !known.contains(marks.key.as_str());
            match there {
                Some(n) if agrees || made_up => claims.give(s, n),
                None if made_up => {
                    self.strangers.insert(std::ptr::from_ref(item.item));
                }
                _ => {}
            }
        }
    }
}

/// An item, and where it is: which list it's in, and its position there.
#[derive(Clone, Copy)]
struct Placed<'a> {
    list: usize,
    at: usize,
    item: &'a Value,
}

fn placed(list: usize, value: Option<&Value>) -> Vec<Placed<'_>> {
    let items = value.and_then(Value::as_array).into_iter().flatten();
    items
        .enumerate()
        .map(|(at, item)| Placed { list, at, item })
        .collect()
}

/// Which stored item each item sent has, and which stored ones are taken, both
/// by position.
struct Claims {
    found: Vec<Option<usize>>,
    taken: Vec<bool>,
}

impl Claims {
    fn give(&mut self, sent: usize, stored: usize) {
        self.found[sent] = Some(stored);
        self.taken[stored] = true;
    }

    /// Pair what is left on both sides wherever the keys are the same, in order.
    fn pair_by<K: Eq + Hash>(
        &mut self,
        sent_key: impl Fn(usize) -> K,
        stored_key: impl Fn(usize) -> K,
    ) {
        let mut free: HashMap<K, VecDeque<usize>> = HashMap::new();
        for n in (0..self.taken.len()).filter(|n| !self.taken[*n]) {
            free.entry(stored_key(n)).or_default().push_back(n);
        }
        for s in 0..self.found.len() {
            if self.found[s].is_some() {
                continue;
            }
            let next = free.get_mut(&sent_key(s)).and_then(VecDeque::pop_front);
            if let Some(n) = next {
                self.give(s, n);
            }
        }
    }
}

/// What an item is known by.
struct Marks {
    /// Each of its read-only values.
    own: Vec<String>,
    /// All of those.
    key: String,
    /// Those and the ones of the lists inside.
    deep: String,
}

impl Marks {
    fn of(kept: &[&Field], inner: &[&Field], fields: Option<&Map<String, Value>>) -> Self {
        let own: Vec<String> = kept
            .iter()
            .map(|part| mark(part, fields.and_then(|fields| fields.get(&part.key))))
            .collect();
        let key = own.join(",");
        let mut deep = key.clone();
        for part in inner {
            deep.push(';');
            mark_list(&mut deep, part, inner_list(part, fields));
        }
        Self { own, key, deep }
    }
}

/// Add what the items of `list` in `value` are known by to `out`.
fn mark_list(out: &mut String, list: &Field, value: Option<&Value>) {
    out.push('[');
    for item in value.and_then(Value::as_array).into_iter().flatten() {
        let group = match list.kind {
            Kind::Blocks => list.block_of(item),
            _ => Some(list),
        };
        out.push('{');
        if let Some(group) = group {
            if list.kind == Kind::Blocks {
                write_canonical(out, &Value::from(group.key.as_str()));
                out.push(':');
            }
            let (kept, inner) = group.kept_parts();
            out.push_str(&Marks::of(&kept, &inner, fields_of(list, item)).deep);
        }
        out.push('}');
    }
    out.push(']');
}

/// The value of `part` in words that are the same for whatever the form may
/// make of it: `10` for a stored `10.0`, blank text for `null`.
fn mark(part: &Field, value: Option<&Value>) -> String {
    let Some(value) = value else {
        return MISSING.to_string();
    };
    let blank = is_blank(Some(value))
        || value.as_array().is_some_and(Vec::is_empty)
        || (part.kind == Kind::Boolean && *value == Value::Bool(false));
    if blank {
        return BLANK.to_string();
    }
    let moment = value
        .as_str()
        .filter(|_| part.kind == Kind::Datetime)
        .and_then(utc);
    let mut text = String::new();
    match moment {
        Some(moment) => write_canonical(&mut text, &moment.into()),
        None => write_canonical(&mut text, value),
    }
    text
}

/// Whether `mark`, that of `part` in an item sent, says no more than a new item
/// does.
fn is_untouched(part: &Field, mark_sent: &str) -> bool {
    mark_sent == MISSING || mark_sent == BLANK || mark_sent == mark(part, part.default.as_ref())
}

/// `value` as JSON, with keys in one order and numbers written one way.
fn write_canonical(out: &mut String, value: &Value) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for item in items {
                write_canonical(out, item);
                out.push(',');
            }
            out.push(']');
        }
        Value::Object(fields) => {
            let mut fields: Vec<_> = fields.iter().collect();
            fields.sort_unstable_by_key(|(key, _)| *key);
            out.push('{');
            for (key, value) in fields {
                write_canonical(out, &Value::from(key.as_str()));
                out.push(':');
                write_canonical(out, value);
                out.push(',');
            }
            out.push('}');
        }
        // Writing to a `String` doesn't fail.
        Value::Number(number) => {
            let _ = match number.as_f64() {
                Some(number) => write!(out, "{number}"),
                None => write!(out, "{number}"),
            };
        }
        other => {
            let _ = write!(out, "{other}");
        }
    }
}

/// Whether `item`, sent for the blocks `list`, stands for a whole stored one:
/// it has a reference, or a type that isn't declared.
fn is_whole(list: &Field, item: &Value) -> bool {
    item.get("ref").is_some() || !list.declares(item)
}

/// A block in full.
fn whole(item: &Value) -> String {
    let mut text = String::new();
    for key in ["type", "data"] {
        match item.get(key) {
            Some(value) => write_canonical(&mut text, value),
            None => text.push_str(MISSING),
        }
        text.push(',');
    }
    text
}

/// The values of `item`, one of `list`.
fn fields_of<'a>(list: &Field, item: &'a Value) -> Option<&'a Map<String, Value>> {
    match list.kind {
        Kind::Blocks => item.get("data")?.as_object(),
        _ => item.as_object(),
    }
}

/// The list `part` among the `fields` of an item, as it is checked: its default
/// if it's left out.
fn inner_list<'a>(part: &'a Field, fields: Option<&'a Map<String, Value>>) -> Option<&'a Value> {
    fields
        .and_then(|fields| fields.get(&part.key))
        .or(part.default.as_ref())
}

impl Field {
    /// Whether the items of this list have to be found among the stored ones.
    fn has_kept_items(&self) -> bool {
        self.kind == Kind::Blocks
            || self.any_item(|part| part.readonly || part.kind == Kind::Blocks)
    }

    /// The read-only fields of an item, and the lists in it whose own items
    /// have to be found.
    fn kept_parts(&self) -> (Vec<&Field>, Vec<&Field>) {
        let parts = &self.look.list.fields;
        (
            parts.iter().filter(|part| part.readonly).collect(),
            parts
                .iter()
                .filter(|part| part.is_list() && part.has_kept_items())
                .collect(),
        )
    }

    /// Whether `value`, sent for this read-only field of an item, is what a new
    /// item has.
    pub(super) fn is_untouched_by(&self, value: Option<&Value>) -> bool {
        is_untouched(self, &mark(self, value))
    }

    /// What this read-only field holds in a new item: its default, even when
    /// it's `required` and has none, since nobody could fill it in.
    pub(super) fn starting_value(&self) -> Value {
        self.check_value(self.default.as_ref(), self.kind != Kind::Boolean, None)
            .unwrap_or_else(|_| self.default.clone().unwrap_or_default())
    }
}
