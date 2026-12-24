//! Who made it.

use super::parts::{press_on, put, ring, size_of};
use crate::theme::{voice, SOFT, WHITE};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use std::f32::consts::TAU;

const HOME: &str = "https://saake.dev/";
const BLUE: Color32 = Color32::from_rgb(124, 140, 255);
/// Seconds for one turn, the same as everywhere else Saake signs.
const ROUND: f64 = 12.0;

/// Five arms, wider towards their ends.
fn star(ui: &Ui, middle: Pos2, size: f32) {
    let turn = (ui.input(|input| input.time) / ROUND).fract() as f32 * TAU;
    // It wanders a little while it turns.
    let middle = middle + vec2(1.0 - turn.cos(), -turn.sin()) * size * 0.09;
    for arm in 0..5 {
        let way = Vec2::angled(turn - TAU / 4.0 + arm as f32 * TAU / 5.0);
        let at = |along: f32, aside: f32| middle + (way * along + way.rot90() * aside) * size;
        let points = vec![at(0.0, -0.05), at(0.17, -0.055), at(0.46, -0.085), at(0.46, 0.085), at(0.17, 0.055), at(0.0, 0.05)];
        ui.painter().add(Shape::convex_polygon(points, BLUE, Stroke::NONE));
    }
}

/// Says where it ended.
pub fn show(ui: &Ui, at: Pos2) -> f32 {
    let (by, name) = (voice(17.0, 480.0, 108.0, -0.02), voice(17.0, 700.0, 108.0, -0.02));
    let (first, second) = (by.job("Made with care by ", SOFT), name.job("Saake", WHITE));
    let (one, two) = (size_of(ui, first.clone()), size_of(ui, second.clone()));
    let area = Rect::from_min_size(at, vec2(one.x + two.x + 38.0, 44.0));
    let response = press_on(ui, area, "saake", "Made with care by Saake", false);
    let y = area.center().y;
    put(ui, pos2(area.left(), y), Align2::LEFT_CENTER, first);
    let name = put(ui, pos2(area.left() + one.x, y), Align2::LEFT_CENTER, second);
    if response.hovered() {
        ui.painter().hline(name.x_range(), name.bottom() + 1.0, Stroke::new(1.5, WHITE));
    }
    star(ui, pos2(name.right() + 19.0, y), 19.0);
    ring(ui, &response, 8.0);
    if response.clicked() {
        crate::here::open(HOME);
    }
    area.bottom()
}
