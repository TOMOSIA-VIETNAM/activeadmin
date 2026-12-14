//! Which files a [`Field::file`] takes, and how big.

use crate::resource::{Field, Kind};

/// Biggest file a field takes unless [`Field::max_size`] says otherwise.
pub(crate) const MAX_BYTES: u64 = 10 * 1024 * 1024;

/// Extensions that name the same kind of file, keyed by the one it's known by.
const ALIASES: [(&str, &[&str]); 7] = [
    ("jpg", &["jpg", "jpeg", "jpe", "jfif"]),
    ("tif", &["tif", "tiff"]),
    ("mpg", &["mpg", "mpeg"]),
    ("mp4", &["mp4", "m4v"]),
    ("ogg", &["ogg", "oga", "ogv", "opus"]),
    ("heif", &["heif", "heic"]),
    ("mid", &["mid", "midi"]),
];

/// The families that can be asked for whole, as `image/*`.
const FAMILIES: [&str; 3] = ["audio/", "image/", "video/"];

impl Field {
    /// The only files a [`Field::file`] takes. Each is either a type, such as
    /// `image/*` or `application/pdf`, or an extension, such as `.csv`.
    ///
    /// A type is told by what's in the file, and the name must end to match.
    /// An extension only looks at the name, so use it for kinds that can't be
    /// told by their content.
    ///
    /// ```ignore
    /// Field::file("contract").accept(&["application/pdf", ".docx"])
    /// ```
    #[must_use]
    pub fn accept(mut self, kinds: &[&str]) -> Self {
        self.accept = Some(kinds.iter().map(|k| k.to_ascii_lowercase()).collect());
        self
    }

    /// The biggest file a [`Field::file`] takes, in bytes. 10 MB unless said.
    ///
    /// An upload is held in memory while it's stored.
    ///
    /// ```ignore
    /// Field::file("video").max_size(50 * 1024 * 1024)
    /// ```
    #[must_use]
    pub fn max_size(mut self, bytes: u64) -> Self {
        self.max_size = Some(bytes);
        self
    }

    pub(crate) fn size_limit(&self) -> u64 {
        self.max_size.unwrap_or(MAX_BYTES)
    }

    /// Whether a file called `name` holding `content` is one this takes.
    pub(crate) fn accepts_file(&self, name: &str, content: &[u8]) -> bool {
        let Some(kinds) = &self.accept else {
            return true;
        };
        let name = name.to_lowercase();
        let found = infer::get(content);
        kinds.iter().any(|kind| {
            if kind.starts_with('.') {
                return name.ends_with(kind.as_str());
            }
            // The name has to agree, so a page can't pass as a picture.
            found.is_some_and(|found| {
                let mime = found.mime_type();
                let wanted = match kind.strip_suffix('*') {
                    Some(family) => mime.starts_with(family),
                    None => mime == kind,
                };
                wanted && ends_as(&name, found.extension())
            })
        })
    }

    /// What's wrong with what [`Field::accept`] or [`Field::max_size`] were
    /// given.
    pub(crate) fn bad_upload_rule(&self) -> Option<String> {
        if self.accept.is_none() && self.max_size.is_none() {
            return None;
        }
        if self.kind != Kind::File {
            return Some("only a file field can limit what's uploaded".into());
        }
        if self.max_size == Some(0) {
            return Some("`max_size` must be more than 0".into());
        }
        let kinds = self.accept.as_ref()?;
        if kinds.is_empty() {
            return Some("`accept` needs at least one type or extension".into());
        }
        let known = |kind: &str| match kind.strip_prefix('.') {
            Some(extension) => !extension.is_empty() && !extension.contains(['/', '*']),
            None => match kind.strip_suffix('*') {
                Some(family) => FAMILIES.contains(&family),
                None => infer::is_mime_supported(kind),
            },
        };
        let unknown = kinds.iter().find(|kind| !known(kind))?;
        Some(format!(
            "`{unknown}` can't be told from a file's content; give an extension such as `.csv`"
        ))
    }
}

/// Whether `name` ends the way a file of the kind known as `extension` does.
fn ends_as(name: &str, extension: &str) -> bool {
    let Some((_, ending)) = name.rsplit_once('.') else {
        return false;
    };
    ALIASES
        .iter()
        .find(|(known, _)| *known == extension)
        .map_or(ending == extension, |(_, all)| all.contains(&ending))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";
    const JPEG: &[u8] = b"\xff\xd8\xff\xe0rest";
    const PDF: &[u8] = b"%PDF-1.7 rest";

    #[test]
    fn tells_a_type_by_content_and_name_together() {
        let pictures = Field::file("photo").accept(&["image/*"]);
        assert!(pictures.accepts_file("a.PNG", PNG));
        assert!(pictures.accepts_file("a.jpeg", JPEG));
        assert!(!pictures.accepts_file("a.png", PDF));
        assert!(!pictures.accepts_file("a.png", b"<html>"));
        assert!(!pictures.accepts_file("page.html", PNG));
        assert!(!pictures.accepts_file("png", PNG));

        let papers = Field::file("paper").accept(&["application/pdf", ".CSV"]);
        assert!(papers.accepts_file("a.pdf", PDF));
        assert!(papers.accepts_file("a.csv", b"a,b"));
        assert!(!papers.accepts_file("a.png", PNG));
        assert!(!papers.accepts_file("csv", b"a,b"));

        assert!(Field::file("any").accepts_file("a.exe", b"MZ"));
    }

    #[test]
    fn refuses_rules_it_could_not_keep() {
        for kinds in [
            &["image/*", "application/pdf", ".csv"][..],
            &["video/*", "audio/*", "application/zip"],
        ] {
            assert_eq!(Field::file("f").accept(kinds).bad_upload_rule(), None);
        }
        for kinds in [
            &[][..],
            &["text/csv"],
            &["text/*"],
            &["image/svg+xml"],
            &["pdf"],
            &["."],
            &["*/*"],
        ] {
            let field = Field::file("f").accept(kinds);
            assert!(field.bad_upload_rule().is_some(), "{kinds:?}");
        }
        assert!(Field::text("f").max_size(1).bad_upload_rule().is_some());
        assert!(Field::file("f").max_size(0).bad_upload_rule().is_some());
    }
}
