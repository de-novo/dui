//! The light a surface reflects (`surfaceLighting` with `surfaceLightingBlend`,
//! `surfaceReflection` and `surfaceRelief`).
//!
//! The shading is that of Compose's `Modifier.illuminate`: a Blinn-Phong reflection with a
//! Schlick Fresnel term, seen from straight above, over the content of the box
//! (`LightShader.android.kt`, `SurfaceGeometryShaders.android.kt` and `Light.kt` of
//! `androidx.compose.ui:ui-android` 1.14.0-alpha03, Apache-2.0,
//! <https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-android/>). WinUI names only
//! the kind of a light; no host here shows what its surfaces reflect, so a bare keyword is
//! reported.

use super::{
    continuous_corner::{self, Reach},
    painter::{SharedPainter, hidden},
    radii::{EllipticalRadii, elliptical_radii},
    style_values::{Rect, Values, frame, keyword},
};
use crate::{
    paint_order::Painted,
    parse_color,
    raster::{self, Pixel, Raster},
};
use dui_layout::BoxNode;
use gpui::{Pixels, Point, Window};

pub(super) const KIND_ONLY: &str =
    "a light known only by its kind has no color or place to be drawn with";
const UNREADABLE: &str = "the lights of a surface cannot be read";
const LOST: &str = "the element a light is placed at is not in the tree";
const LARGE: &str = "the lit surface is too large for the CPU raster";

/// Where the place of a light counts from.
#[derive(Clone, Debug, PartialEq)]
enum Origin {
    Surface,
    Page,
    Element(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cone {
    to: [f32; 2],
    degrees: f32,
    penumbra: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum Source {
    /// The direction toward the light.
    Distant([f32; 3]),
    Placed {
        from: Origin,
        at: [f32; 2],
        height: f32,
        /// The distance at which the light ends, or 0 for one that does not.
        falloff: f32,
        cone: Option<Cone>,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct Light {
    source: Source,
    /// In linear light.
    color: [f32; 3],
    strength: f32,
}

/// What the surface makes of light, its colors in linear light with their alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Material {
    diffuse: Option<[f32; 4]>,
    specular: Option<([f32; 4], f32)>,
    fresnel: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Relief {
    /// Out of the box at its bevel (1), into it (-1), or flat.
    tilt: f32,
    thickness: f32,
    bevel: f32,
}

/// A lit surface; its lengths are pixels of the model.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Surface {
    lights: Vec<Light>,
    material: Material,
    relief: Relief,
}

/// The text of a quoted value.
pub(super) fn quoted<'v>(values: &'v Values, property: &str) -> Option<&'v str> {
    keyword(values, property)?
        .strip_prefix('"')?
        .strip_suffix('"')
}

fn linear(color: &str) -> Option<[f32; 4]> {
    let color = parse_color(color)?
        .to_be_bytes()
        .map(|v| f32::from(v) / 255.0);
    let light = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Some([light(color[0]), light(color[1]), light(color[2]), color[3]])
}

fn encoded(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn number(word: Option<&str>) -> Option<f32> {
    word?.parse().ok().filter(|value: &f32| value.is_finite())
}

impl Light {
    fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let placed = match words.next()? {
            "distant" => {
                let [x, y, z] = [words.next(), words.next(), words.next()].map(number);
                Some([x?, y?, z?])
            }
            "point" | "spot" => None,
            _ => return None,
        };
        let spot = text.starts_with("spot");
        let (mut color, mut strength) = (None, 1.0);
        let mut place = None;
        let mut falloff = 0.0;
        let (mut to, mut degrees, mut penumbra) = ([0.0; 2], None, 0.0);
        while let Some(word) = words.next() {
            match word {
                "color" => color = Some(linear(words.next()?)?),
                "intensity" => strength = number(words.next())?,
                "falloff" => falloff = number(words.next())?,
                "to" => to = [number(words.next())?, number(words.next())?],
                "cone" => degrees = Some(number(words.next())?),
                "penumbra" => penumbra = number(words.next())?,
                "at" => {
                    let from = match words.next()? {
                        "local" => Origin::Surface,
                        "global" => Origin::Page,
                        id => Origin::Element(id.strip_prefix('#')?.to_owned()),
                    };
                    let at = [number(words.next())?, number(words.next())?];
                    place = Some((from, at, number(words.next())?));
                }
                _ => return None,
            }
        }
        let [red, green, blue, alpha] = color?;
        let source = match placed {
            Some(direction) => Source::Distant(direction),
            None => {
                let (from, at, height) = place?;
                let cone = match (spot, degrees) {
                    (true, Some(degrees)) => Some(Cone {
                        to,
                        degrees,
                        penumbra,
                    }),
                    (true, None) => return None,
                    (false, _) => None,
                };
                Source::Placed {
                    from,
                    at,
                    height,
                    falloff,
                    cone,
                }
            }
        };
        Some(Self {
            source,
            color: [red, green, blue],
            strength: strength * alpha,
        })
    }
}

impl Material {
    fn read(text: &str) -> Option<Self> {
        let mut out = Self::default();
        for part in text.split(',') {
            let mut words = part.split_whitespace();
            match words.next()? {
                "diffuse" => out.diffuse = Some(linear(words.next()?)?),
                "specular" => {
                    out.specular = Some((linear(words.next()?)?, number(words.next())?));
                }
                "fresnel" => out.fresnel = Some((number(words.next())?, number(words.next())?)),
                _ => return None,
            }
        }
        Some(out)
    }
}

impl Relief {
    fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let tilt = match words.next()? {
            "flat" => 0.0,
            "convex" => 1.0,
            "concave" => -1.0,
            _ => return None,
        };
        Some(Self {
            tilt,
            thickness: words.next().map_or(Some(0.0), |word| number(Some(word)))?,
            bevel: words.next().map_or(Some(0.0), |word| number(Some(word)))?,
        })
    }
}

impl Surface {
    /// `None` for a surface without lights.
    pub(super) fn of(values: &Values) -> Option<Result<Self, &'static str>> {
        let lights = match keyword(values, "surfaceLighting") {
            None | Some("none") => return None,
            Some(_) => quoted(values, "surfaceLighting"),
        };
        let Some(lights) = lights else {
            return Some(Err(KIND_ONLY));
        };
        // Without a value of its own a surface is flat and reflects nothing.
        fn part<T: Default>(values: &Values, name: &str, read: fn(&str) -> Option<T>) -> Option<T> {
            quoted(values, name).map_or(Some(T::default()), read)
        }
        let read = || {
            Some(Self {
                lights: lights.split(',').map(Light::read).collect::<Option<_>>()?,
                material: part(values, "surfaceReflection", Material::read)?,
                relief: part(values, "surfaceRelief", Relief::read)?,
            })
        };
        Some(read().ok_or(UNREADABLE))
    }

    /// The elements lights are placed at.
    pub(super) fn anchors(&self) -> impl Iterator<Item = &str> {
        self.lights.iter().filter_map(|light| match &light.source {
            Source::Placed {
                from: Origin::Element(id),
                ..
            } => Some(id.as_str()),
            Source::Placed { .. } | Source::Distant(_) => None,
        })
    }

    /// The lights with their places counted from the top left corner of the box at `corner`.
    /// `None` when the element of one is not known.
    fn placed(
        mut self,
        corner: (f32, f32),
        unit: f32,
        element: &dyn Fn(&str) -> Option<(f32, f32)>,
    ) -> Option<Self> {
        for light in &mut self.lights {
            let Source::Placed { from, at, .. } = &mut light.source else {
                continue;
            };
            let origin = match from {
                Origin::Surface => continue,
                Origin::Page => (0.0, 0.0),
                Origin::Element(id) => element(id)?,
            };
            at[0] += (origin.0 - corner.0) / unit;
            at[1] += (origin.1 - corner.1) / unit;
            *from = Origin::Surface;
        }
        Some(self)
    }
}

/// The mode the light is mixed with what is under it by, unless it only lies over it.
pub(super) fn blend_mode(values: &Values) -> Option<&str> {
    keyword(values, "surfaceLightingBlend")
        .filter(|mode| *mode != "normal" && matches!(Surface::of(values), Some(Ok(_))))
}

/// Whether light lies over the content of the box.
pub(crate) fn lit(values: &Values) -> bool {
    matches!(Surface::of(values), Some(Ok(_)))
}

/// Whether the light is drawn, and why not. `None` for other properties.
pub(super) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    match property {
        "surfaceLighting" | "surfaceReflection" | "surfaceRelief" => {
            Some(Surface::of(values).map_or(Ok(()), |surface| surface.map(|_| ())))
        }
        "surfaceLightingBlend" => Some(
            if keyword(values, property).is_none_or(crate::blend::known) {
                Ok(())
            } else {
                Err("the blend mode of a surface's light is not known")
            },
        ),
        _ => None,
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit_vector(value: [f32; 3]) -> [f32; 3] {
    let length = dot(value, value).sqrt();
    if length > 0.0 {
        value.map(|part| part / length)
    } else {
        [0.0; 3]
    }
}

/// How a light that a ray `toward` it reaches from `distance` away is weakened by its cone.
fn cone_share(cone: Cone, toward: [f32; 3], height: f32) -> f32 {
    let outer = cone.degrees.to_radians();
    let inner = outer * (1.0 - cone.penumbra);
    let scale = 1.0 / (inner.cos() - outer.cos()).max(1e-4);
    let axis = unit_vector([cone.to[0], cone.to[1], -height]);
    let along = -dot(toward, axis);
    ((along - outer.cos()) * scale).clamp(0.0, 1.0).powi(2)
}

/// A box with its corners, in pixels of the model from its own top left corner.
pub(super) struct Outline {
    pub(super) size: (f32, f32),
    /// The radii from the top left corner on, clockwise.
    pub(super) corners: [f32; 4],
    /// How far the corners reach that are continuous.
    pub(super) continuous: [Option<Reach>; 4],
    /// The length of a pixel of the screen.
    pub(super) pixel: f32,
}

impl Outline {
    /// The distance to the outline, negative inside, and the direction out of it.
    pub(super) fn distance(&self, (x, y): (f32, f32)) -> (f32, [f32; 2]) {
        let half = (self.size.0 / 2.0, self.size.1 / 2.0);
        let (x, y) = (x - half.0, y - half.1);
        let corner = match (x < 0.0, y < 0.0) {
            (true, true) => 0,
            (false, true) => 1,
            (false, false) => 2,
            (true, false) => 3,
        };
        let radius = self.corners[corner];
        let sign = |value: f32| if value < 0.0 { -1.0 } else { 1.0 };
        if let Some(reach) = self.continuous[corner].filter(|_| radius > 0.0) {
            let at = ((half.0 - x.abs()) / radius, (half.1 - y.abs()) / radius);
            if at.0 < reach.across && at.1 < reach.down {
                let (distance, out) = reach.distance(at);
                return (distance * radius, [-out[0] * sign(x), -out[1] * sign(y)]);
            }
        }
        let radius = if self.continuous[corner].is_some() {
            0.0
        } else {
            radius
        };
        let edge = (x.abs() - half.0 + radius, y.abs() - half.1 + radius);
        let out = (edge.0.max(0.0), edge.1.max(0.0));
        let length = out.0.hypot(out.1);
        let normal = if length > 0.0 {
            [out.0 / length, out.1 / length]
        } else if edge.0 > edge.1 {
            [1.0, 0.0]
        } else {
            [0.0, 1.0]
        };
        (
            edge.0.max(edge.1).min(0.0) + length - radius,
            [normal[0] * sign(x), normal[1] * sign(y)],
        )
    }
}

impl Surface {
    /// Which way the surface looks at a point, and how much of the pixel there it covers.
    fn normal(&self, outline: &Outline, at: (f32, f32)) -> Option<([f32; 3], f32)> {
        let (distance, out) = outline.distance(at);
        let cover = (0.5 - distance / outline.pixel).clamp(0.0, 1.0);
        if cover <= 0.0 {
            return None;
        }
        let share = if self.relief.bevel > 0.0 {
            distance.min(0.0) / self.relief.bevel
        } else {
            -1.0
        };
        if share <= -1.0 || self.relief.tilt == 0.0 {
            return Some(([0.0, 0.0, 1.0], cover));
        }
        let (sin, cos) = ((share + 1.0) * std::f32::consts::FRAC_PI_2).sin_cos();
        let lean = self.relief.tilt * sin;
        Some(([out[0] * lean, out[1] * lean, cos], cover))
    }

    /// The direction toward a light from a point, and what is left of its strength there.
    fn ray(&self, light: &Light, (x, y): (f32, f32)) -> ([f32; 3], f32) {
        match &light.source {
            Source::Distant(direction) => (unit_vector(*direction), light.strength),
            Source::Placed {
                at,
                height,
                falloff,
                cone,
                ..
            } => {
                let height = height - self.relief.thickness;
                let to = [at[0] - x, at[1] - y, height];
                let distance = dot(to, to).sqrt();
                let toward = unit_vector(to);
                let mut left = light.strength;
                if *falloff > 0.0 {
                    left *= (1.0 - distance / falloff).clamp(0.0, 1.0).powi(2);
                }
                if let Some(cone) = cone {
                    left *= cone_share(*cone, toward, height);
                }
                (toward, left)
            }
        }
    }

    /// The premultiplied color the surface sends up from a point.
    fn shade(&self, outline: &Outline, at: (f32, f32)) -> Pixel {
        let Some((normal, cover)) = self.normal(outline, at) else {
            return Pixel::default();
        };
        let material = &self.material;
        let fresnel = material.fresnel.map(|(reflectivity, intensity)| {
            let edge = (1.0 - normal[2].clamp(0.0, 1.0)).powi(5);
            intensity * (reflectivity + (1.0 - reflectivity) * edge)
        });
        let (mut color, mut alpha) = ([0.0f32; 3], 0.0f32);
        for light in &self.lights {
            let (toward, strength) = self.ray(light, at);
            let facing = dot(normal, toward);
            if facing <= 0.0 || strength <= 0.0 {
                continue;
            }
            let mut add = |tint: [f32; 3], weight: f32| {
                for channel in 0..3 {
                    color[channel] += tint[channel] * light.color[channel] * weight;
                }
                alpha += weight;
            };
            if let Some([red, green, blue, share]) = material.diffuse {
                add([red, green, blue], share * strength * facing);
            }
            if let Some(([red, green, blue, share], shininess)) = material.specular {
                let half = unit_vector([toward[0], toward[1], toward[2] + 1.0]);
                let shine = dot(normal, half).max(0.0).powf(shininess);
                add([red, green, blue], share * strength * shine);
            }
            if let Some(fresnel) = fresnel {
                add([1.0; 3], strength * fresnel * facing);
            }
        }
        let alpha = alpha.clamp(0.0, 1.0);
        let [red, green, blue] = color.map(|part| encoded(part / (alpha + 1e-4)) * alpha * cover);
        [red, green, blue, alpha * cover]
    }

    /// Lays the light over `out`, whose box is `area` with `unit` painted pixels per pixel of
    /// the model, mixed by `mode`.
    fn lay(&self, out: &mut Raster, area: Rect, unit: f32, corners: EllipticalRadii, look: Look) {
        let outline = Outline {
            size: (
                f32::from(area.size.width) / unit,
                f32::from(area.size.height) / unit,
            ),
            corners: corners.across().map(|radius| radius / unit),
            continuous: continuous_corner::reaches(corners),
            pixel: 1.0 / (out.scale * unit),
        };
        let (left, top) = (f32::from(area.left()), f32::from(area.top()));
        for row in 0..out.height {
            for column in 0..out.width {
                let (x, y) = out.centre(column, row);
                let light = self.shade(&outline, ((x - left) / unit, (y - top) / unit));
                if light[3] > 0.0 {
                    let light = light.map(|value| value * look.opacity);
                    let pixel = &mut out.pixels[(row * out.width + column) as usize];
                    match look.mode {
                        Some(mode) => crate::blend::composite(pixel, light, mode),
                        None => raster::over(pixel, light),
                    }
                }
            }
        }
    }
}

/// How the light is mixed with what is under it.
#[derive(Clone, Copy)]
struct Look<'a> {
    opacity: f32,
    mode: Option<&'a str>,
}

/// The surface of a box with its lights in their places, or why it is not drawn.
fn surface(
    (node, values): (&BoxNode, &Values),
    unit: f32,
    element: &dyn Fn(&str) -> Option<(f32, f32)>,
) -> Option<Surface> {
    let surface = Surface::of(values)?.ok()?;
    let placed = surface.placed((node.x as f32, node.y as f32), unit, element);
    if placed.is_none() {
        raster::report("surfaceLighting", LOST);
    }
    placed
}

/// Lays the light of a box over what `out` holds. `shift` moves layout geometry onto it.
fn draw(
    out: &mut Raster,
    shift: Point<Pixels>,
    of: (&BoxNode, &Values),
    (unit, opacity): (f32, f32),
    element: &dyn Fn(&str) -> Option<(f32, f32)>,
) {
    let Some(surface) = surface(of, unit, element) else {
        return;
    };
    let area = frame(of.0) + shift;
    let mode = blend_mode(of.1);
    let look = Look { opacity, mode };
    surface.lay(out, area, unit, elliptical_radii(of.1, area), look);
}

/// Paints the light of a box over it.
fn paint(
    of: (&BoxNode, &Values),
    (unit, opacity): (f32, f32),
    element: &dyn Fn(&str) -> Option<(f32, f32)>,
    window: &mut Window,
) {
    let Some(surface) = surface(of, unit, element) else {
        return;
    };
    let area = frame(of.0);
    let Some(scale) = raster::fitting_scale(area, window.scale_factor()) else {
        raster::report("surfaceLighting", LARGE);
        return;
    };
    let (local, offset) = raster::local(area, scale);
    let radii = elliptical_radii(of.1, area);
    let key = format!("light:{surface:?}|{local:?}|{radii:?}|{unit}|{opacity}@{scale}");
    let painted = raster::paint_cached(key, offset, window, || {
        let mut out = Raster::new(local, scale)?;
        let look = Look {
            opacity,
            mode: None,
        };
        surface.lay(&mut out, local, unit, radii, look);
        Some(out)
    });
    if painted.is_none() {
        raster::report("surfaceLighting", LARGE);
    }
}

/// The page corners of the elements lights are placed at.
pub(super) type Anchors = std::cell::RefCell<std::collections::BTreeMap<String, (f32, f32)>>;

impl SharedPainter<'_> {
    /// Notes where the elements are that lights are placed at.
    pub(super) fn find_light_anchors(&self, root: &BoxNode) {
        let wanted: Vec<String> = self
            .context
            .styles
            .values()
            .filter_map(|values| Surface::of(values)?.ok())
            .flat_map(|surface| surface.anchors().map(str::to_owned).collect::<Vec<_>>())
            .collect();
        if !wanted.is_empty() {
            self.note_anchors(root, &wanted);
        }
    }

    fn note_anchors(&self, node: &BoxNode, wanted: &[String]) {
        let named = self
            .context
            .nodes
            .get(&node.id)
            .and_then(|entry| entry.pointer("/props/id")?.as_str());
        for id in [Some(node.id.as_str()), named].into_iter().flatten() {
            if wanted.iter().any(|wanted| wanted == id) {
                let corner = (node.x as f32, node.y as f32);
                self.lamps.borrow_mut().insert(id.to_owned(), corner);
            }
        }
        for child in &node.children {
            self.note_anchors(child, wanted);
        }
    }

    fn lamp(&self, id: &str) -> Option<(f32, f32)> {
        self.lamps.borrow().get(id).copied()
    }

    /// Paints the light of a box over what is painted already. Light that mixes with it is
    /// drawn by the CPU group around it, where there is one.
    pub(super) fn paint_light(&self, of: &Painted<'_>, window: &mut Window) {
        let values = self.values(of.node);
        if lit(&values) && !hidden(&values) {
            let look = (self.css_pixel(&of.node.id), of.opacity);
            paint((of.node, &values), look, &|id| self.lamp(id), window);
        }
    }

    /// [`Self::paint_light`] on a CPU raster that `shift` moves layout geometry onto.
    pub(super) fn draw_light(
        &self,
        out: &mut Raster,
        shift: Point<Pixels>,
        node: &BoxNode,
        opacity: f32,
    ) {
        let values = self.values(node);
        if lit(&values) && !hidden(&values) {
            let look = (self.css_pixel(&node.id), opacity);
            draw(out, shift, (node, &values), look, &|id| self.lamp(id));
        }
    }

    /// Whether neither layers nor a drawing lie over the content of a box: light, the lines at
    /// its scrolled edges and its scroll bars may.
    pub(super) fn is_uncovered(&self, node: &BoxNode) -> bool {
        let values = self.values(node);
        let layered = matches!(
            values.get("foregroundLayers"),
            Some(crate::RValue::FillLayers(_))
        );
        !layered && self.drawing_around(node).is_none()
    }

    /// What the light of a box depends on besides its style.
    pub(super) fn light_key(&self, node: &BoxNode) -> Option<String> {
        let surface = Surface::of(self.context.styles.get(&node.id)?)?.ok()?;
        let corner = (node.x as f32, node.y as f32);
        let unit = self.css_pixel(&node.id);
        let placed = surface.placed(corner, unit, &|id| self.lamp(id))?;
        Some(format!("|{:?}", placed.lights))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;
    use gpui::{Bounds, point, px};

    fn values(entries: &[(&str, &str)]) -> Values {
        entries
            .iter()
            .map(|(name, text)| {
                let text = RValue::Keyword(format!("\"{text}\""));
                ((*name).to_owned(), text)
            })
            .collect()
    }

    fn read(entries: &[(&str, &str)]) -> Surface {
        Surface::of(&values(entries))
            .expect("lights")
            .expect("readable")
    }

    fn square() -> Outline {
        Outline {
            size: (100.0, 100.0),
            corners: [0.0; 4],
            continuous: [None; 4],
            pixel: 1.0,
        }
    }

    const ABOVE: &str = "distant 0 0 1 color #ffffffff intensity 0.5";

    #[test]
    fn a_light_from_above_shows_the_diffuse_color_at_its_strength() {
        let surface = read(&[
            ("surfaceLighting", ABOVE),
            ("surfaceReflection", "diffuse #ff0000ff"),
        ]);
        let [red, green, _, alpha] = surface.shade(&square(), (50.0, 50.0));
        assert!((alpha - 0.5).abs() < 1e-3 && (red - 0.5).abs() < 1e-3);
        assert_eq!(green, 0.0);
        // Without a material nothing is reflected.
        assert_eq!(
            read(&[("surfaceLighting", ABOVE)]).shade(&square(), (50.0, 50.0)),
            Pixel::default()
        );
    }

    #[test]
    fn a_bevel_turns_toward_the_light_beside_it() {
        let lit = |relief: &str, x: f32| {
            read(&[
                (
                    "surfaceLighting",
                    "distant 1 0 1 color #ffffffff intensity 1",
                ),
                ("surfaceReflection", "diffuse #ffffffff"),
                ("surfaceRelief", relief),
            ])
            .shade(&square(), (x, 50.0))[3]
        };
        let flat = lit("flat 2 0", 95.0);
        assert!((flat - 0.707).abs() < 1e-2);
        assert!(lit("convex 2 10", 95.0) > flat && lit("concave 2 10", 95.0) < flat);
        assert_eq!(lit("convex 2 10", 50.0), flat);
    }

    #[test]
    fn a_point_light_ends_at_its_falloff_and_a_spot_at_its_cone() {
        let lit = |light: &str, x: f32| {
            read(&[
                ("surfaceLighting", light),
                ("surfaceReflection", "diffuse #ffffffff"),
            ])
            .shade(&square(), (x, 50.0))[3]
        };
        let bulb = "point color #ffffffff intensity 1 at local 0 50 10 falloff 60";
        assert!(lit(bulb, 5.0) > lit(bulb, 30.0) && lit(bulb, 30.0) > 0.0);
        assert_eq!(lit(bulb, 70.0), 0.0);
        let spot = "spot color #ffffffff intensity 1 at local 50 50 40 falloff 0 to 0 0 cone 30 penumbra 0";
        // tan 30° · 40 = 23.
        assert!(lit(spot, 70.0) > 0.0);
        assert_eq!(lit(spot, 76.0), 0.0);
    }

    #[test]
    fn a_light_at_an_element_counts_from_the_corner_of_the_surface() {
        let surface = read(&[(
            "surfaceLighting",
            "point color #ffffffff intensity 1 at #lamp 3 4 10 falloff 0",
        )]);
        assert_eq!(surface.anchors().collect::<Vec<_>>(), ["lamp"]);
        assert!(surface.clone().placed((0.0, 0.0), 1.0, &|_| None).is_none());
        let lamp = |id: &str| (id == "lamp").then_some((100.0, 20.0));
        let placed = surface.placed((40.0, 40.0), 2.0, &lamp).expect("placed");
        let Source::Placed { at, .. } = &placed.lights[0].source else {
            panic!("a place");
        };
        assert_eq!(*at, [33.0, -6.0]);
    }

    #[test]
    fn a_kind_alone_is_not_a_light() {
        let kind = Values::from([("surfaceLighting".into(), RValue::Keyword("spot".into()))]);
        assert_eq!(support(&kind, "surfaceLighting"), Some(Err(KIND_ONLY)));
        assert!(!lit(&kind));
        assert_eq!(support(&Values::new(), "surfaceRelief"), Some(Ok(())));
        assert_eq!(support(&Values::new(), "opacity"), None);
    }

    #[test]
    fn light_is_laid_over_the_pixels_of_the_box_only() {
        let surface = read(&[
            ("surfaceLighting", ABOVE),
            ("surfaceReflection", "diffuse #ffffffff"),
        ]);
        let area = Bounds::from_corners(point(px(2.0), px(2.0)), point(px(6.0), px(6.0)));
        let sheet = Bounds::from_corners(point(px(0.0), px(0.0)), point(px(8.0), px(8.0)));
        let mut out = Raster::new(sheet, 1.0).expect("raster");
        let look = Look {
            opacity: 1.0,
            mode: Some("multiply"),
        };
        out.pixels.fill([0.5, 0.5, 0.5, 1.0]);
        surface.lay(&mut out, area, 1.0, EllipticalRadii::default(), look);
        // White multiplied leaves what it lies on.
        assert!(out.pixels.iter().all(|pixel| (pixel[0] - 0.5).abs() < 1e-3));
        let look = Look {
            opacity: 1.0,
            mode: None,
        };
        surface.lay(&mut out, area, 1.0, EllipticalRadii::default(), look);
        assert_eq!(out.pixels[0][0], 0.5);
        assert!((out.pixels[4 * 8 + 4][0] - 0.75).abs() < 1e-3);
    }
}
