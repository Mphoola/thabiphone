//! Looks up colours and files in an app's table of resources.

use apk_info_axml::ARSC;
use apk_info_axml::structs::{ResTableEntry, ResourceValue, ResourceValueType};

const DEEPEST: u8 = 6;
/// The sharpness that a small icon needs, in dots per inch.
const DENSITY: u16 = 320;
const ANY_DENSITY: u16 = 0xfffe;
const NIGHT_MASK: u8 = 0x30;
const NIGHT: u8 = 0x20;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// As alpha, red, green and blue.
    Colour(u32),
    File(String),
}

/// Reads `@7f0d0000`, a reference by number.
pub fn reference(text: &str) -> Option<u32> {
    u32::from_str_radix(text.strip_prefix('@')?, 16).ok()
}

/// Every version of a resource, the best one for an icon first.
pub fn values(table: &ARSC, id: u32) -> Vec<Value> {
    let mut found = Vec::new();
    collect(table, id, 0, &mut found);
    // Drawings fit every density. Then the smallest that is sharp enough.
    found.sort_by_key(|(density, _)| match *density {
        ANY_DENSITY => (0, 0),
        density if density >= DENSITY => (1, density),
        density => (2, u16::MAX - density),
    });
    found.into_iter().map(|(_, value)| value).collect()
}

fn collect(table: &ARSC, id: u32, depth: u8, found: &mut Vec<(u16, Value)>) {
    if depth > DEEPEST {
        return;
    }
    let package = table
        .packages()
        .find(|package| package.header.id & 0xff == id >> 24);
    let (kind, entry) = ((id >> 16) as u8, id as u16);
    for (config, types) in package.iter().flat_map(|package| &package.resources) {
        if config.get_screen_layout_ui_smallest_width().1 & NIGHT_MASK == NIGHT {
            continue;
        }
        let value = match types.get(&kind).and_then(|entries| entries.find(entry)) {
            Some(ResTableEntry::Default(entry)) => &entry.value,
            Some(ResTableEntry::Compact(entry)) => &ResourceValue {
                size: 8,
                res: 0,
                data_type: ResourceValueType::from((entry.flags >> 8) as u8),
                data: entry.data,
            },
            _ => continue,
        };
        let density = config.get_orientation_touchscreen_density().2;
        match value.data_type {
            ResourceValueType::Reference | ResourceValueType::DynamicReference => {
                collect(table, value.data, depth + 1, found);
            }
            ResourceValueType::String => {
                found.push((density, Value::File(table.value_to_string(value))));
            }
            ResourceValueType::ColorArgb8
            | ResourceValueType::ColorRgb8
            | ResourceValueType::ColorArgb4
            | ResourceValueType::ColorRgb4 => found.push((density, Value::Colour(value.data))),
            _ => {}
        }
    }
}
