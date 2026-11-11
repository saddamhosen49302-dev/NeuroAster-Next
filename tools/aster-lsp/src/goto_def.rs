//! Go-to-definition: byte span -> LSP Location.

use tower_lsp::lsp_types::{Location, Position, Range, Url};

use crate::hover::definition_at;
use crate::position::byte_to_position;

pub fn location_at(content: &str, offset: usize, uri: &Url) -> Option<Location> {
    let (ds, de) = definition_at(content, offset)?;
    let start: Position = byte_to_position(content, ds);
    let end: Position = byte_to_position(content, de);
    Some(Location {
        uri: uri.clone(),
        range: Range { start, end },
    })
}
