// sovereign-rust/v1 {"id":"web_ui.scene","purpose":"Project bounded three-dimensional scenes and expose camera and object controls."}

use std::rc::Rc;

use dioxus::prelude::*;

const MAX_BLOCKS: usize = 54;

#[derive(Clone, PartialEq)]
pub(crate) struct Block {
    pub center: [f64; 3],
    pub size: [f64; 3],
    pub tone: &'static str,
    pub label: String,
    pub detail: String,
}

impl Block {
    pub fn new(
        center: [f64; 3],
        size: [f64; 3],
        tone: &'static str,
        label: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            center,
            size,
            tone,
            label: label.into(),
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Copy)]
struct Camera {
    azimuth: f64,
    tilt: f64,
    zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            azimuth: -0.44,
            tilt: 0.63,
            zoom: 1.0,
        }
    }
}

#[derive(PartialEq)]
struct Face {
    object: usize,
    side: usize,
    depth: f64,
    points: String,
}

// The marker shares the camera projection and stays above its selected block.
#[allow(clippy::arithmetic_side_effects)]
fn marker(block: &Block, camera: Camera) -> (f64, f64) {
    let [x, y, z] = block.center;
    let [_, _, height] = block.size;
    let (sin, cos) = camera.azimuth.sin_cos();
    let (rise, run) = camera.tilt.sin_cos();
    let scale = 38.0 * camera.zoom;
    (
        360.0 + (cos * x - sin * y) * scale,
        143.0 + ((sin * x + cos * y) * rise - (z + height / 2.0 + 0.18) * run) * scale,
    )
}

// These operations are exclusively visual coordinates bounded by the source mesh and camera.
#[allow(clippy::arithmetic_side_effects)]
fn project(blocks: &[Block], camera: Camera) -> Vec<Face> {
    let (sin, cos) = camera.azimuth.sin_cos();
    let (rise, run) = camera.tilt.sin_cos();
    let scale = 38.0 * camera.zoom;
    let mut faces = Vec::new();
    for (object, block) in blocks.iter().take(MAX_BLOCKS).enumerate() {
        let [cx, cy, cz] = block.center;
        let [dx, dy, dz] = block.size.map(|extent| extent / 2.0);
        let a = [cx - dx, cy - dy, cz - dz];
        let b = [cx + dx, cy - dy, cz - dz];
        let c = [cx + dx, cy + dy, cz - dz];
        let d = [cx - dx, cy + dy, cz - dz];
        let e = [cx - dx, cy - dy, cz + dz];
        let f = [cx + dx, cy - dy, cz + dz];
        let g = [cx + dx, cy + dy, cz + dz];
        let h = [cx - dx, cy + dy, cz + dz];
        let surfaces = [
            ([a, b, f, e], -run * cos),
            ([b, c, g, f], run * sin),
            ([c, d, h, g], run * cos),
            ([d, a, e, h], -run * sin),
            ([e, f, g, h], rise),
            ([d, c, b, a], -rise),
        ];
        for (side, (vertices, normal)) in surfaces.into_iter().enumerate() {
            if normal <= 0.0 {
                continue;
            }
            let mut points = String::new();
            let mut depth = 0.0;
            for [x, y, z] in vertices {
                let horizontal = cos * x - sin * y;
                let forward = sin * x + cos * y;
                let vertical = -forward * rise + z * run;
                depth += forward * run + z * rise;
                points.push_str(&format!(
                    "{:.2},{:.2} ",
                    360.0 + horizontal * scale,
                    143.0 - vertical * scale
                ));
            }
            faces.push(Face {
                object,
                side,
                depth,
                points,
            });
        }
    }
    // Draw the foundation first so its large faces cannot hide objects mounted on it.
    faces.sort_by(|left, right| {
        (left.object != 0)
            .cmp(&(right.object != 0))
            .then_with(|| left.depth.total_cmp(&right.depth))
    });
    faces
}

#[allow(clippy::arithmetic_side_effects)]
fn adjust(camera: &mut Camera, bearing: f64, pitch: f64, magnification: f64) {
    camera.azimuth = (camera.azimuth + bearing).rem_euclid(core::f64::consts::TAU);
    camera.tilt = (camera.tilt + pitch).clamp(0.22, 1.25);
    camera.zoom = (camera.zoom * magnification).clamp(0.65, 1.55);
}

#[component]
pub(crate) fn Scene(
    name: &'static str,
    blocks: Rc<[Block]>,
    selected: usize,
    #[props(default)] show_marker: bool,
    on_select: EventHandler<usize>,
) -> Element {
    let mut camera = use_signal(Camera::default);
    let faces = use_memo(use_reactive((&blocks,), move |(blocks,)| {
        project(&blocks, camera())
    }));
    let faces = faces.read();
    let choice = blocks.get(selected);
    rsx! {
        div { class: "scene-view",
            svg { class: "scene-canvas", view_box: "0 0 720 290", role: "img", "aria-label": "{name}",
                for face in faces.iter() {
                    if let Some(block) = blocks.get(face.object) {
                        {
                            let object = face.object;
                            rsx! {
                                polygon {
                                    key: "{face.object}-{face.side}",
                                    points: "{face.points}",
                                    class: "scene-face face-{face.side}",
                                    "data-selected": if face.object == selected { "true" } else { "false" },
                                    fill: block.tone,
                                    onclick: move |_| on_select.call(object),
                                }
                            }
                        }
                    }
                }
                if let Some(block) = choice.filter(|_| show_marker) {
                    {
                        let (x, y) = marker(block, camera());
                        rsx! { circle { class: "stage-marker", cx: "{x:.2}", cy: "{y:.2}", r: "5.5", "aria-hidden": "true" } }
                    }
                }
            }
            div { class: "scene-toolbar", role: "group", aria_label: "3D camera",
                button { r#type: "button", class: "secondary", aria_label: "Orbit left", onclick: move |_| adjust(&mut camera.write(), -0.22, 0.0, 1.0), "←" }
                button { r#type: "button", class: "secondary", aria_label: "Orbit right", onclick: move |_| adjust(&mut camera.write(), 0.22, 0.0, 1.0), "→" }
                button { r#type: "button", class: "secondary", aria_label: "Tilt up", onclick: move |_| adjust(&mut camera.write(), 0.0, 0.15, 1.0), "↑" }
                button { r#type: "button", class: "secondary", aria_label: "Tilt down", onclick: move |_| adjust(&mut camera.write(), 0.0, -0.15, 1.0), "↓" }
                button { r#type: "button", class: "secondary", aria_label: "3D zoom in", onclick: move |_| adjust(&mut camera.write(), 0.0, 0.0, 1.18), "+" }
                button { r#type: "button", class: "secondary", aria_label: "3D zoom out", onclick: move |_| adjust(&mut camera.write(), 0.0, 0.0, 0.85), "−" }
                button { r#type: "button", class: "secondary", onclick: move |_| camera.set(Camera::default()), "Reset camera" }
            }
            if let Some(block) = choice {
                p { class: "scene-detail",
                    strong { "{block.label}" } " · {block.detail}"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Block, Camera, MAX_BLOCKS, adjust, project};

    #[test]
    fn projection_is_bounded_and_camera_changes_coordinates() -> Result<(), &'static str> {
        let block = Block::new([0.0; 3], [1.0; 3], "#32bae6", "Test", "Geometry");
        let blocks = vec![block; 64];
        let mut camera = Camera::default();
        let before = project(&blocks, camera);
        assert_eq!(before.len(), MAX_BLOCKS.checked_mul(3).ok_or("face bound")?);
        let points = &before.first().ok_or("visible face")?.points;
        adjust(&mut camera, 0.22, 0.0, 1.1);
        let after = project(&blocks, camera);
        assert_ne!(Some(points), after.first().map(|face| &face.points));
        assert!(after.windows(2).all(|pair| match pair {
            [left, right] => left.object == 0 || left.depth <= right.depth,
            _ => false,
        }));
        Ok(())
    }
}
