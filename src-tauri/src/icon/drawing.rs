//! Turns Android's drawing instructions into SVG.
//!
//! Only numbers, colours and the letters of a path get into the result, so an
//! app cannot place anything else in the interface. `None` means that a
//! drawing uses something that is not known here.

use std::collections::HashMap;
use std::fmt::Write;

use apk_info_axml::{ARSC, AXML};
use apk_info_xml::Element;

use super::bitmap;
use super::resources::{Value, reference, values};

const DEEPEST: u8 = 8;
/// A layer is 108 units wide, and Android shows the 72 in the middle.
const LAYER: Area = Area {
    x: 0.0,
    y: 0.0,
    width: 108.0,
    height: 108.0,
};

#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

pub struct Artist<'a> {
    files: &'a HashMap<String, Vec<u8>>,
    table: &'a ARSC,
    /// A file that has to be read before the drawing can be finished.
    pub missing: Option<String>,
    gradients: String,
    count: u32,
}

impl<'a> Artist<'a> {
    pub fn new(files: &'a HashMap<String, Vec<u8>>, table: &'a ARSC) -> Self {
        Self {
            files,
            table,
            missing: None,
            gradients: String::new(),
            count: 0,
        }
    }

    pub fn icon(&mut self, content: &[u8]) -> Option<String> {
        let xml = AXML::new(&mut &*content, None).ok()?;
        let view = match xml.root.name() {
            "adaptive-icon" => "18 18 72 72",
            _ => "0 0 108 108",
        };
        let drawing = self.element(&xml.root, LAYER, 0)?;
        Some(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}"><defs>{}</defs>{drawing}</svg>"#,
            self.gradients
        ))
    }

    /// The best version of a resource whose files are all known.
    fn value(&mut self, text: &str) -> Option<Value> {
        if let Some(colour) = colour(text) {
            return Some(Value::Colour(colour));
        }
        values(self.table, reference(text)?).into_iter().next()
    }

    fn file(&mut self, name: &str) -> Option<&'a [u8]> {
        let content = self.files.get(name);
        if content.is_none() {
            self.missing.get_or_insert_with(|| name.to_owned());
        }
        content.map(Vec::as_slice)
    }

    fn drawable(&mut self, text: &str, area: Area, depth: u8) -> Option<String> {
        if depth > DEEPEST {
            return None;
        }
        let Area {
            x,
            y,
            width,
            height,
        } = area;
        match self.value(text)? {
            Value::Colour(colour) => Some(format!(
                r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" {}/>"#,
                paint("fill", colour, 1.0)
            )),
            Value::File(name) => {
                let content = self.file(&name)?;
                if let Some(url) = bitmap(content) {
                    return Some(format!(
                        r#"<image x="{x}" y="{y}" width="{width}" height="{height}" href="{url}"/>"#
                    ));
                }
                let xml = AXML::new(&mut &*content, None).ok()?;
                self.element(&xml.root, area, depth + 1)
            }
        }
    }

    /// What an element draws by reference, or with an element inside it.
    fn content(&mut self, element: &Element, area: Area, depth: u8) -> Option<String> {
        match element.attr("drawable") {
            Some(drawable) => self.drawable(drawable, area, depth + 1),
            None => self.element(element.childrens().next()?, area, depth + 1),
        }
    }

    fn element(&mut self, element: &Element, area: Area, depth: u8) -> Option<String> {
        if depth > DEEPEST {
            return None;
        }
        match element.name() {
            "adaptive-icon" => {
                let mut both = String::new();
                for name in ["background", "foreground"] {
                    let layer = element.childrens().find(|part| part.name() == name)?;
                    both += &self.content(layer, area, depth)?;
                }
                Some(both)
            }
            "layer-list" => {
                let mut all = String::new();
                for item in element.childrens().filter(|part| part.name() == "item") {
                    all += &self.content(
                        item,
                        inside(item, area, ["left", "top", "right", "bottom"], None)?,
                        depth,
                    )?;
                }
                Some(all)
            }
            "inset" => {
                let sides = ["insetLeft", "insetTop", "insetRight", "insetBottom"];
                let area = inside(element, area, sides, element.attr("inset"))?;
                self.content(element, area, depth)
            }
            "bitmap" => self.drawable(element.attr("src")?, area, depth + 1),
            "color" => self.drawable(element.attr("color")?, area, depth + 1),
            "shape" => self.shape(element, area),
            "vector" => self.vector(element, area),
            _ => None,
        }
    }

    fn shape(&mut self, shape: &Element, area: Area) -> Option<String> {
        let part = |name: &str| shape.childrens().find(|part| part.name() == name);
        let fill = if let Some(gradient) = part("gradient") {
            self.shape_gradient(gradient, area)?
        } else {
            self.paint("fill", part("solid")?.attr("color")?, 1.0)?
        };
        let Area {
            x,
            y,
            width,
            height,
        } = area;
        Some(match shape.attr("shape") {
            Some("1" | "oval") => {
                let (rx, ry) = (width / 2.0, height / 2.0);
                format!(
                    r#"<ellipse cx="{}" cy="{}" rx="{rx}" ry="{ry}" {fill}/>"#,
                    x + rx,
                    y + ry
                )
            }
            None | Some("0" | "rectangle") => {
                format!(r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" {fill}/>"#)
            }
            _ => return None,
        })
    }

    /// The gradient of a shape runs along an angle, from side to side.
    fn shape_gradient(&mut self, gradient: &Element, area: Area) -> Option<String> {
        if !matches!(gradient.attr("type"), None | Some("0" | "linear")) {
            return None;
        }
        let angle = number(gradient.attr("angle")).unwrap_or(0.0).to_radians();
        let (dx, dy) = (angle.cos(), -angle.sin());
        let (cx, cy) = (area.x + area.width / 2.0, area.y + area.height / 2.0);
        let reach = (dx.abs() * area.width + dy.abs() * area.height) / 2.0;
        let stops = self.stops(gradient)?;
        Some(self.add_gradient(
            "linearGradient",
            &format!(
                r#"x1="{}" y1="{}" x2="{}" y2="{}""#,
                cx - dx * reach,
                cy - dy * reach,
                cx + dx * reach,
                cy + dy * reach
            ),
            &stops,
            "fill",
        ))
    }

    fn vector(&mut self, vector: &Element, area: Area) -> Option<String> {
        let width = number(vector.attr("viewportWidth"))?;
        let height = number(vector.attr("viewportHeight"))?;
        let alpha = number(vector.attr("alpha")).unwrap_or(1.0);
        let inside = self.parts(vector, 0)?;
        Some(format!(
            r#"<svg x="{}" y="{}" width="{}" height="{}" viewBox="0 0 {width} {height}" preserveAspectRatio="none" opacity="{alpha}">{inside}</svg>"#,
            area.x, area.y, area.width, area.height
        ))
    }

    fn parts(&mut self, parent: &Element, depth: u8) -> Option<String> {
        if depth > DEEPEST {
            return None;
        }
        let mut all = String::new();
        let mut open = 0;
        for part in parent.childrens() {
            match part.name() {
                "path" => all += &self.path(part)?,
                "group" => {
                    let inside = self.parts(part, depth + 1)?;
                    let value = |name: &str, usual: f32| number(part.attr(name)).unwrap_or(usual);
                    let (x, y) = (value("pivotX", 0.0), value("pivotY", 0.0));
                    write!(
                        all,
                        r#"<g transform="translate({} {}) rotate({}) scale({} {}) translate({} {})">{inside}</g>"#,
                        value("translateX", 0.0) + x,
                        value("translateY", 0.0) + y,
                        value("rotation", 0.0),
                        value("scaleX", 1.0),
                        value("scaleY", 1.0),
                        -x,
                        -y
                    )
                    .ok()?;
                }
                // It cuts everything that follows in the same group.
                "clip-path" => {
                    self.count += 1;
                    let (id, data) = (self.count, path_data(part)?);
                    write!(
                        all,
                        r#"<clipPath id="c{id}"><path d="{data}"/></clipPath><g clip-path="url(#c{id})">"#
                    )
                    .ok()?;
                    open += 1;
                }
                _ => return None,
            }
        }
        Some(all + &"</g>".repeat(open))
    }

    fn path(&mut self, path: &Element) -> Option<String> {
        let data = path_data(path)?;
        let alpha = |name: &str| number(path.attr(name)).unwrap_or(1.0);
        let fill = match path.attr("fillColor") {
            Some(fill) => self.paint("fill", fill, alpha("fillAlpha"))?,
            None => r#"fill="none""#.into(),
        };
        let rule = match path.attr("fillType") {
            Some("1" | "evenOdd") => r#" fill-rule="evenodd""#,
            _ => "",
        };
        let mut stroke = String::new();
        if let Some(colour) = path.attr("strokeColor") {
            let paint = self.paint("stroke", colour, alpha("strokeAlpha"))?;
            let width = number(path.attr("strokeWidth")).unwrap_or(0.0);
            let cap = match path.attr("strokeLineCap") {
                Some("1" | "round") => "round",
                Some("2" | "square") => "square",
                _ => "butt",
            };
            let join = match path.attr("strokeLineJoin") {
                Some("1" | "round") => "round",
                Some("2" | "bevel") => "bevel",
                _ => "miter",
            };
            stroke = format!(
                r#" {paint} stroke-width="{width}" stroke-linecap="{cap}" stroke-linejoin="{join}""#
            );
        }
        Some(format!(r#"<path d="{data}" {fill}{rule}{stroke}/>"#))
    }

    /// `usage` is `fill` or `stroke`.
    fn paint(&mut self, usage: &str, text: &str, alpha: f32) -> Option<String> {
        match self.value(text)? {
            Value::Colour(colour) => Some(paint(usage, colour, alpha)),
            Value::File(name) => {
                let content = self.file(&name)?;
                let xml = AXML::new(&mut &*content, None).ok()?;
                let paint = self.gradient(&xml.root, usage)?;
                Some(format!(r#"{paint} {usage}-opacity="{alpha}""#))
            }
        }
    }

    fn gradient(&mut self, gradient: &Element, usage: &str) -> Option<String> {
        if gradient.name() != "gradient" {
            return None;
        }
        let stops = self.stops(gradient)?;
        let value = |name: &str| number(gradient.attr(name)).unwrap_or(0.0);
        let (kind, place) = match gradient.attr("type") {
            None | Some("0" | "linear") => (
                "linearGradient",
                format!(
                    r#"x1="{}" y1="{}" x2="{}" y2="{}""#,
                    value("startX"),
                    value("startY"),
                    value("endX"),
                    value("endY")
                ),
            ),
            Some("1" | "radial") => (
                "radialGradient",
                format!(
                    r#"cx="{}" cy="{}" r="{}""#,
                    value("centerX"),
                    value("centerY"),
                    value("gradientRadius")
                ),
            ),
            _ => return None,
        };
        Some(self.add_gradient(kind, &place, &stops, usage))
    }

    fn stops(&mut self, gradient: &Element) -> Option<String> {
        let mut colours = Vec::new();
        for item in gradient.childrens().filter(|part| part.name() == "item") {
            colours.push((number(item.attr("offset"))?, item.attr("color")?));
        }
        if colours.is_empty() {
            for (offset, name) in [(0.0, "startColor"), (0.5, "centerColor"), (1.0, "endColor")] {
                if let Some(colour) = gradient.attr(name) {
                    colours.push((offset, colour));
                }
            }
        }
        let mut stops = String::new();
        for (offset, colour) in colours {
            let Value::Colour(colour) = self.value(colour)? else {
                return None;
            };
            write!(
                stops,
                r#"<stop offset="{offset}" {}/>"#,
                paint("stop", colour, 1.0)
            )
            .ok()?;
        }
        Some(stops)
    }

    fn add_gradient(&mut self, kind: &str, place: &str, stops: &str, usage: &str) -> String {
        self.count += 1;
        let id = self.count;
        self.gradients += &format!(
            r#"<{kind} id="g{id}" gradientUnits="userSpaceOnUse" {place}>{stops}</{kind}>"#
        );
        format!(r#"{usage}="url(#g{id})""#)
    }
}

/// Reads `#ff102030`, or one of the few colours of Android itself in use.
fn colour(text: &str) -> Option<u32> {
    if let Some(digits) = text.strip_prefix('#') {
        return u32::from_str_radix(digits, 16).ok();
    }
    match text.rsplit('/').next()? {
        "white" => Some(0xffff_ffff),
        "black" => Some(0xff00_0000),
        "transparent" => Some(0),
        _ => None,
    }
}

fn paint(usage: &str, colour: u32, alpha: f32) -> String {
    let name = if usage == "stop" { "stop-color" } else { usage };
    let opacity = (colour >> 24) as f32 / 255.0 * alpha;
    format!(
        r##"{name}="#{:06x}" {usage}-opacity="{opacity}""##,
        colour & 0x00ff_ffff
    )
}

/// A number, also with a unit such as `108dip`.
fn number(text: Option<&str>) -> Option<f32> {
    let text = text?.trim_end_matches(|letter: char| letter.is_ascii_alphabetic());
    text.parse().ok().filter(|number: &f32| number.is_finite())
}

/// Distances count in units of the layer, or in per cent of the area.
fn inside(element: &Element, area: Area, sides: [&str; 4], all: Option<&str>) -> Option<Area> {
    let distance = |name: &str, whole: f32| match element.attr(name).or(all) {
        None => Some(0.0),
        Some(text) => match text.strip_suffix('%') {
            Some(share) => Some(number(Some(share))? / 100.0 * whole),
            None => number(Some(text)),
        },
    };
    let [left, top, right, bottom] = sides;
    let (left, right) = (distance(left, area.width)?, distance(right, area.width)?);
    let (top, bottom) = (distance(top, area.height)?, distance(bottom, area.height)?);
    let area = Area {
        x: area.x + left,
        y: area.y + top,
        width: area.width - left - right,
        height: area.height - top - bottom,
    };
    (area.width > 0.0 && area.height > 0.0).then_some(area)
}

fn path_data(path: &Element) -> Option<&str> {
    let data = path.attr("pathData")?;
    data.chars()
        .all(|letter| letter.is_ascii_alphanumeric() || " .,+-\n\r\t".contains(letter))
        .then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(name: &str, attributes: &[(&str, &str)]) -> Element {
        let mut element = Element::new(name);
        for (name, value) in attributes {
            element.set_attribute(name, value);
        }
        element
    }

    #[test]
    fn a_path_cannot_leave_its_place() {
        let good = element("path", &[("pathData", "M1,2 L-3.5e2,4z")]);
        assert_eq!(path_data(&good), Some("M1,2 L-3.5e2,4z"));
        let bad = element("path", &[("pathData", r#"M0"/><script>"#)]);
        assert_eq!(path_data(&bad), None);
    }

    #[test]
    fn reads_colours_and_numbers() {
        assert_eq!(colour("#80ff0000"), Some(0x80ff_0000));
        assert_eq!(colour("@android:color/white"), Some(0xffff_ffff));
        assert_eq!(colour("@7f010203"), None);
        assert_eq!(number(Some("108dip")), Some(108.0));
        assert_eq!(number(Some("NaN")), None);
        assert_eq!(
            paint("fill", 0xff10_2030, 0.5),
            r##"fill="#102030" fill-opacity="0.5""##
        );
    }

    #[test]
    fn an_inset_leaves_the_middle() {
        let inset = element("inset", &[("insetLeft", "25%"), ("insetTop", "8dip")]);
        let sides = ["insetLeft", "insetTop", "insetRight", "insetBottom"];
        let area = inside(&inset, LAYER, sides, None).unwrap();
        assert_eq!(
            (area.x, area.y, area.width, area.height),
            (27.0, 8.0, 81.0, 100.0)
        );
        assert!(inside(&inset, LAYER, sides, Some("80%")).is_none());
    }

    fn parent(name: &str, attributes: &[(&str, &str)], parts: Vec<Element>) -> Element {
        let mut parent = element(name, attributes);
        parts.into_iter().for_each(|part| parent.append_child(part));
        parent
    }

    fn draw(root: &Element) -> Option<String> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.apk");
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        let mut content = Vec::new();
        let mut table = archive.by_name("resources.arsc").unwrap();
        std::io::Read::read_to_end(&mut table, &mut content).unwrap();
        let table = ARSC::new(&mut content.as_slice()).unwrap();
        Artist::new(&HashMap::new(), &table).element(root, LAYER, 0)
    }

    #[test]
    fn both_layers_of_an_icon_are_drawn() {
        let size = [("viewportWidth", "24"), ("viewportHeight", "24")];
        let path = element(
            "path",
            &[("pathData", "M4,4h16z"), ("fillColor", "#ffffffff")],
        );
        let group = [("rotation", "45"), ("pivotX", "12"), ("pivotY", "12")];
        let vector = parent("vector", &size, vec![parent("group", &group, vec![path])]);
        let back = element("background", &[("drawable", "#ff0b6e60")]);
        let icon = parent(
            "adaptive-icon",
            &[],
            vec![back, parent("foreground", &[], vec![vector])],
        );

        let svg = draw(&icon).unwrap();

        let (below, above) = svg.split_once("<svg").unwrap();
        assert!(below.contains(r##"fill="#0b6e60""##), "{below}");
        assert!(above.contains(r#"viewBox="0 0 24 24""#), "{above}");
        assert!(above.contains("translate(12 12) rotate(45) scale(1 1) translate(-12 -12)"));
        assert!(above.contains(r#"<path d="M4,4h16z""#), "{above}");
    }

    #[test]
    fn something_unknown_gives_no_half_drawing() {
        let size = [("viewportWidth", "24"), ("viewportHeight", "24")];
        let known = element(
            "path",
            &[("pathData", "M4,4h16z"), ("fillColor", "#ffffffff")],
        );
        let themed = element(
            "path",
            &[("pathData", "M0,0z"), ("fillColor", "?colorAccent")],
        );
        assert_eq!(draw(&parent("vector", &size, vec![known, themed])), None);
        assert_eq!(draw(&element("animated-vector", &[])), None);
    }
}
