//! Pictures inside formatted text.
//!
//! An `<img>` can't send a sign-in token, so these are served to anyone who has
//! the address, which holds a random id. They're kept apart from the files of
//! [`Field::file`], which are never served that way.

use std::{path::Path, time::SystemTime};

use crate::Context;

use crate::resource::{Field, Resource};

/// Where the panel serves pictures.
const PICTURES: &str = "/pictures/";
/// Where they are in the app's storage.
const FOLDER: &str = "station-pictures/";

/// The kinds a picture may be, as its extension and content type. No SVG: it
/// can carry script.
const TYPES: [(&str, &str); 4] = [
    ("gif", "image/gif"),
    ("jpg", "image/jpeg"),
    ("png", "image/png"),
    ("webp", "image/webp"),
];

/// The extension for `content`, going by how it starts rather than by what the
/// file was called.
pub(crate) fn extension_of(content: &[u8]) -> Option<&'static str> {
    match content {
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', ..] => Some("png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

/// A picture the panel stored: `table/field/id/image.ext`.
#[derive(Debug, PartialEq)]
pub(crate) struct Picture<'a> {
    pub table: &'a str,
    pub field: &'a str,
    tail: &'a str,
    pub content_type: &'static str,
}

impl<'a> Picture<'a> {
    /// Reads `table/field/id/image.ext`, refusing anything else, so it can't
    /// name a file outside the pictures.
    pub(crate) fn parse(tail: &'a str) -> Option<Self> {
        let plain = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        };
        let mut parts = tail.split('/');
        let (table, field, id, file) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        // The address of a field of items has dots, between plain keys.
        let address = field.split('.').all(plain);
        if parts.next().is_some() || !address || ![table, id].into_iter().all(plain) {
            return None;
        }
        let extension = file.strip_prefix("image.")?;
        let (_, content_type) = TYPES.iter().find(|(known, _)| *known == extension)?;
        Some(Self {
            table,
            field,
            tail,
            content_type,
        })
    }

    /// Reads the address of a picture, as it appears in the text.
    pub(crate) fn at(url: &'a str, base: &str) -> Option<(Self, Option<&'a str>)> {
        let parse = |tail| {
            let (tail, tenant) = Self::split(tail)?;
            Some((Self::parse(tail)?, tenant))
        };
        // A configured prefix or tenant key may itself be named "pictures".
        // Prefer the current mount and the original default to guessing a split.
        for known in [base, crate::active_admin::DEFAULT_PATH] {
            if let Some(picture) = url
                .strip_prefix(known)
                .and_then(|path| path.strip_prefix(PICTURES))
                .and_then(parse)
            {
                return Some(picture);
            }
        }
        let mut candidates = url.char_indices().filter_map(|(at, _)| {
            let tail = url[at..].strip_prefix(PICTURES)?;
            if !crate::active_admin::valid_base(&url[..at]) {
                return None;
            }
            parse(tail)
        });
        let picture = candidates.next()?;
        candidates.next().is_none().then_some(picture)
    }

    /// The same relative object name can be used in each tenant's storage.
    pub(crate) fn split(path: &'a str) -> Option<(&'a str, Option<&'a str>)> {
        match path.split_once('/')? {
            (key, tail) if tail.bytes().filter(|&c| c == b'/').count() == 3 => {
                crate::tenant::valid_key(key).then_some((tail, Some(key)))
            }
            _ => Some((path, None)),
        }
    }

    pub(crate) fn url(&self, base: &str, tenant: Option<&str>) -> String {
        match tenant {
            Some(key) => format!("{base}{PICTURES}{key}/{}", self.tail),
            None => format!("{base}{PICTURES}{}", self.tail),
        }
    }

    pub(crate) fn path(&self) -> String {
        format!("{FOLDER}{}", self.tail)
    }
}

impl Field {
    /// Where the panel serves pictures from, on this field and those of its
    /// items.
    pub(crate) fn set_picture_base(&mut self, base: &std::sync::Arc<str>) {
        if self.pictures {
            self.picture_base = Some(base.clone());
        }
        for item in &mut self.look.list.fields {
            item.set_picture_base(base);
        }
    }

    /// Let pictures be put into a [`Field::rich_text`], by dropping, pasting or
    /// picking them. PNG, JPEG, GIF and WebP, up to 10 MB.
    ///
    /// **Anyone with a picture's address can see it**, signed in or not, so
    /// that your own pages can show it. The address can't be guessed.
    ///
    /// ```ignore
    /// Field::rich_text("body").pictures()
    /// ```
    #[must_use]
    pub fn pictures(mut self) -> Self {
        self.pictures = true;
        self
    }
}

impl Resource {
    /// Delete pictures uploaded for `field` before `cutoff` that none of the
    /// `used_in` columns mentions. Returns how many went.
    pub(crate) async fn sweep_pictures(
        &self,
        ctx: &Context,
        field: &str,
        used_in: &[(&Resource, &str)],
        tenant: Option<&str>,
        cutoff: SystemTime,
    ) -> Result<usize, String> {
        let folder = format!("{FOLDER}{}/{field}/", self.repo.table());
        let entries = ctx
            .storage
            .list(Path::new(&folder), true)
            .await
            .map_err(|e| e.to_string())?;
        let mut deleted = 0;
        'files: for entry in entries {
            let old = entry
                .last_modified
                .is_some_and(|at| SystemTime::from(at) <= cutoff);
            let Some(picture) = entry.path.strip_prefix(FOLDER).and_then(Picture::parse) else {
                continue;
            };
            if entry.is_dir || !old {
                continue;
            }
            // Text can be copied from one record or field to another.
            // The stable suffix also identifies links saved before a path change.
            let url = picture.url("", tenant);
            for (resource, column) in used_in {
                let holders = resource
                    .repo
                    .count_containing(&ctx.db, column, &url)
                    .await
                    .map_err(|e| e.to_string())?;
                if holders > 0 {
                    continue 'files;
                }
            }
            ctx.storage
                .delete(Path::new(&picture.path()))
                .await
                .map_err(|e| e.to_string())?;
            deleted += 1;
        }
        Ok(deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_pictures_by_their_content() {
        assert_eq!(extension_of(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(extension_of(b"\xff\xd8\xff\xe0rest"), Some("jpg"));
        assert_eq!(extension_of(b"GIF89arest"), Some("gif"));
        assert_eq!(extension_of(b"RIFF\0\0\0\0WEBPrest"), Some("webp"));
        assert_eq!(extension_of(b"<svg onload=alert(1)>"), None);
        assert_eq!(extension_of(b"<html>"), None);
        assert_eq!(extension_of(b""), None);
    }

    #[test]
    fn keeps_picture_mount_segments_separate_from_tenant_keys() {
        let url = "/pictures/pictures/posts/body/ab/image.png";
        let (picture, tenant) = Picture::at(url, "/pictures").unwrap();
        assert_eq!(tenant, None);
        assert_eq!(picture.url("/pictures", tenant), url);

        let legacy = "/admin/pictures/pictures/posts/body/ab/image.png";
        let (_, tenant) = Picture::at(legacy, "/office").unwrap();
        assert_eq!(tenant, Some("pictures"));
        assert_eq!(Picture::at(url, "/office"), None);
    }

    #[test]
    fn reads_only_the_addresses_it_made() {
        let (picture, _) =
            Picture::at("/admin/pictures/posts/body/ab-12/image.png", "/admin").unwrap();
        assert_eq!((picture.table, picture.field), ("posts", "body"));
        assert_eq!(
            picture.path(),
            "station-pictures/posts/body/ab-12/image.png"
        );
        for other in [
            "/admin/pictures/posts/body/ab/image.svg",
            "/admin/pictures/posts/body/ab/secret.png",
            "/admin/pictures/posts/body/../image.png",
            "/admin/pictures/posts/body/ab/image.png/more",
            "/admin/pictures/posts/body/ab/image.png?x=1",
            "/admin/pictures/posts/image.png",
            "https://evil.test/admin/pictures/posts/body/ab/image.png",
            "//evil.test/image.png",
        ] {
            assert_eq!(Picture::at(other, "/admin"), None, "{other}");
        }
    }
}
