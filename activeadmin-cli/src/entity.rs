//! Read the columns of a SeaORM entity from its source file.

use quote::ToTokens;
use syn::{ext::IdentExt, Fields, Item};

#[derive(Debug)]
pub struct Column {
    pub name: String,
    /// The Rust type, without `Option`.
    pub ty: String,
    pub nullable: bool,
    pub long_text: bool,
    /// Part of the table's primary key.
    pub primary_key: bool,
}

pub fn columns(source: &str) -> Result<Vec<Column>, String> {
    let file = syn::parse_file(source).map_err(|e| format!("can't parse the entity: {e}"))?;
    let model = file
        .items
        .iter()
        .find_map(|item| match item {
            Item::Struct(s) if s.ident == "Model" => Some(s),
            _ => None,
        })
        .ok_or("the entity has no `Model` struct")?;
    let Fields::Named(fields) = &model.fields else {
        return Err("`Model` has no named fields".to_string());
    };

    Ok(fields
        .named
        .iter()
        .filter_map(|field| {
            // `r#type` is the column `type`.
            let name = field.ident.as_ref()?.unraw().to_string();
            let ty = field.ty.to_token_stream().to_string().replace(' ', "");
            let inner = ty.strip_prefix("Option<").and_then(|t| t.strip_suffix('>'));
            let long_text = field.attrs.iter().any(|a| {
                a.to_token_stream()
                    .to_string()
                    .contains("column_type = \"Text\"")
            });
            let primary_key = field
                .attrs
                .iter()
                .any(|a| a.to_token_stream().to_string().contains("primary_key"));
            Some(Column {
                name,
                primary_key,
                nullable: inner.is_some(),
                ty: inner.unwrap_or(&ty).to_string(),
                long_text,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_raw_identifier_without_its_prefix() {
        let columns = columns("pub struct Model { pub r#type: String }").unwrap();
        assert_eq!(columns[0].name, "type");
    }
}
