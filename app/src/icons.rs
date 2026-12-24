//! The signs on the buttons, on a field of 24 by 24, written the way drawings on the web are.

use egui::epaint::PathStroke;
use egui::{Color32, Painter, Pos2, Rect, Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Next,
    Back,
    Stop,
    Close,
    Full,
    Queue,
    Look,
    Loud,
    Mute,
    Mic,
    Settings,
    Star,
    Add,
    Tv,
    Clip,
    Minimize,
    Maximize,
    Out,
    App,
    Shuffle,
    Repeat,
}

impl Icon {
    const fn path(self) -> &'static str {
        match self {
            Self::Play => "M8 5.2v13.6L19 12z",
            Self::Pause => "M7 5h3.6v14H7zM13.4 5H17v14h-3.6z",
            Self::Next => "M6 6v12l9-6zM16.5 6H18.5v12h-2z",
            Self::Back => "M18 6v12l-9-6zM5.5 6h2v12h-2z",
            Self::Stop => "M7 7h10v10H7z",
            Self::Close => "M6 6l12 12M18 6L6 18",
            Self::Full => "M9 4H4v5M15 4h5v5M4 15v5h5M20 15v5h-5",
            Self::Queue => "M4 7h16M4 12h16M4 17h9",
            Self::Look => "M4 15c2.7 0 2.7-7 5.3-7s2.7 9 5.4 9 2.6-6 5.3-6M4 12h16",
            Self::Loud => "M5 9.5v5h3.2L13 18.5v-13L8.2 9.5zM16.5 9a4.5 4.5 0 0 1 0 6",
            Self::Mute => "M5 9.5v5h3.2L13 18.5v-13L8.2 9.5zM16.5 10l4 4m0-4-4 4",
            Self::Mic => "M12 4a2.7 2.7 0 0 1 2.7 2.7v4.6a2.7 2.7 0 0 1-5.4 0V6.7A2.7 2.7 0 0 1 12 4zM6 11.5a6 6 0 0 0 12 0M12 17.5V20.5",
            Self::Settings => "M4 8h9M17 8h3M4 16h3M11 16h9M17 8a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM11 16a2 2 0 1 1-4 0 2 2 0 0 1 4 0z",
            Self::Star => "M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8-5.2-2.7-5.2 2.7 1-5.8-4.200-4.1 5.8-.8z",
            Self::Add => "M12 5v14M5 12h14",
            Self::Tv => "M4.5 6h15a1 1 0 0 1 1 1v9.5a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zM8.5 20.5h7",
            Self::Clip => "M18.5 12a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0zM13.5 12a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0z",
            Self::Minimize => "M6.5 12h11",
            Self::Maximize => "M7 7h10v10H7z",
            Self::Out => "M14 4.5h5.5V10M19.5 4.5l-8 8M17.5 14v4a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 18V8A1.5 1.5 0 0 1 6 6.5h4",
            Self::App => {
                "M6 4.5h12a1.5 1.5 0 0 1 1.5 1.5v12a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 18V6A1.5 1.5 0 0 1 6 4.5zM8.5 14.5v-3M12 16v-8M15.5 14v-4"
            }
            Self::Shuffle => "M4 7h3.5l9 10H20M4 17h3.5l2.7-3M13.8 10l2.7-3H20M17.5 4.5L20 7l-2.5 2.5M17.5 14.5L20 17l-2.5 2.5",
            Self::Repeat => "M5 12V9a2 2 0 0 1 2-2h11M15.5 4.5L18 7l-2.5 2.5M19 12v3a2 2 0 0 1-2 2H6M8.5 14.5L6 17l2.5 2.5",
        }
    }

    const fn solid(self) -> bool {
        matches!(self, Self::Play | Self::Pause | Self::Next | Self::Back | Self::Stop)
    }

    /// Draws it into a square of `size` around `middle`.
    pub fn paint(self, painter: &Painter, middle: Pos2, size: f32, colour: Color32) {
        let area = Rect::from_center_size(middle, egui::Vec2::splat(size));
        for (line, closed) in lines(self.path()) {
            let points: Vec<Pos2> = line.iter().map(|[x, y]| area.min + egui::vec2(*x, *y) * size / 24.0).collect();
            let stroke = PathStroke::new(size * 1.7 / 24.0, colour);
            painter.add(match (self.solid(), closed) {
                (true, _) => Shape::convex_polygon(points, colour, PathStroke::NONE),
                (false, true) => Shape::closed_line(points, stroke),
                (false, false) => Shape::line(points, stroke),
            });
        }
    }
}

type Point = [f32; 2];

/// Reads a drawing into lines of straight pieces, and whether each comes back to where it began. Knows as much of the
/// language as the signs above need: M, L, H, V, C, S, A of a circle, and Z.
fn lines(path: &str) -> Vec<(Vec<Point>, bool)> {
    let mut read = Reader { rest: path.as_bytes() };
    let mut done: Vec<(Vec<Point>, bool)> = vec![];
    let ([mut x, mut y], mut bend) = ([0.0, 0.0], None::<Point>);
    let mut order = b'M';
    while let Some(next) = read.order(order) {
        order = next;
        let (ox, oy) = if order.is_ascii_lowercase() { (x, y) } else { (0.0, 0.0) };
        let was = bend.take();
        match order.to_ascii_uppercase() {
            b'M' => {
                [x, y] = [ox + read.number(), oy + read.number()];
                done.push((vec![[x, y]], false));
                // More numbers after a start are lines.
                order = if order == b'm' { b'l' } else { b'L' };
                continue;
            }
            b'Z' => {
                if let Some((line, closed)) = done.last_mut() {
                    *closed = true;
                    [x, y] = line[0];
                }
                continue;
            }
            b'H' => x = ox + read.number(),
            b'V' => y = oy + read.number(),
            b'L' => [x, y] = [ox + read.number(), oy + read.number()],
            letter @ (b'C' | b'S') => {
                let from = [x, y];
                let one = if letter == b'C' { [ox + read.number(), oy + read.number()] } else { was.map_or(from, |[bx, by]| [2.0 * x - bx, 2.0 * y - by]) };
                let two = [ox + read.number(), oy + read.number()];
                let to = [ox + read.number(), oy + read.number()];
                for step in 1..12 {
                    let t = step as f32 / 12.0;
                    let at = |i: usize| {
                        let u = 1.0 - t;
                        u * u * u * from[i] + 3.0 * u * u * t * one[i] + 3.0 * u * t * t * two[i] + t * t * t * to[i]
                    };
                    put(&mut done, [at(0), at(1)]);
                }
                bend = Some(two);
                [x, y] = to;
            }
            b'A' => {
                let radius = read.number();
                let _ = (read.number(), read.number());
                let (large, sweep) = (read.flag(), read.flag());
                let to = [ox + read.number(), oy + read.number()];
                arc([x, y], to, radius, large, sweep).into_iter().for_each(|point| put(&mut done, point));
                [x, y] = to;
            }
            _ => break,
        }
        put(&mut done, [x, y]);
    }
    for (line, closed) in &mut done {
        // A line that comes back by itself needs no last piece.
        if *closed && line.len() > 2 && near(line[0], line[line.len() - 1]) {
            line.pop();
        }
    }
    done
}

fn near(a: Point, b: Point) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 0.01
}

fn put(done: &mut [(Vec<Point>, bool)], point: Point) {
    if let Some((line, _)) = done.last_mut().filter(|(line, _)| line.last().is_none_or(|last| !near(*last, point))) {
        line.push(point);
    }
}

fn arc(from: Point, to: Point, radius: f32, large: bool, sweep: bool) -> Vec<Point> {
    let half = [(to[0] - from[0]) / 2.0, (to[1] - from[1]) / 2.0];
    let long = half[0].hypot(half[1]);
    if long < 1e-6 {
        return vec![];
    }
    let radius = radius.max(long);
    let off = (radius * radius - long * long).max(0.0).sqrt() / long * if large == sweep { -1.0 } else { 1.0 };
    let middle = [from[0] + half[0] - half[1] * off, from[1] + half[1] + half[0] * off];
    let angle = |point: Point| (point[1] - middle[1]).atan2(point[0] - middle[0]);
    let start = angle(from);
    let turn = std::f32::consts::TAU;
    let way = if sweep { (angle(to) - start).rem_euclid(turn) } else { (angle(to) - start).rem_euclid(turn) - turn };
    let steps = (way.abs() * radius * 1.6).ceil().clamp(4.0, 28.0);
    (1..steps as usize).map(|i| start + way * i as f32 / steps).map(|a| [middle[0] + a.cos() * radius, middle[1] + a.sin() * radius]).collect()
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl Reader<'_> {
    fn skip(&mut self) {
        while let Some((b' ' | b',', rest)) = self.rest.split_first() {
            self.rest = rest;
        }
    }

    /// The next order, or the last one again when only numbers follow.
    fn order(&mut self, last: u8) -> Option<u8> {
        self.skip();
        let (first, rest) = self.rest.split_first()?;
        if first.is_ascii_alphabetic() {
            self.rest = rest;
            return Some(*first);
        }
        Some(last)
    }

    fn flag(&mut self) -> bool {
        self.skip();
        let Some((first, rest)) = self.rest.split_first() else { return false };
        self.rest = rest;
        *first == b'1'
    }

    fn number(&mut self) -> f32 {
        self.skip();
        let mut dot = false;
        let long = self
            .rest
            .iter()
            .enumerate()
            .take_while(|(i, letter)| match letter {
                b'-' => *i == 0,
                b'.' => !std::mem::replace(&mut dot, true),
                other => other.is_ascii_digit(),
            })
            .count();
        let (number, rest) = self.rest.split_at(long);
        self.rest = rest;
        std::str::from_utf8(number).ok().and_then(|number| number.parse().ok()).unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_drawing() {
        assert_eq!(lines("M6 6l12 12M18 6L6 18"), [(vec![[6.0, 6.0], [18.0, 18.0]], false), (vec![[18.0, 6.0], [6.0, 18.0]], false)]);
        assert_eq!(lines("M7 5h3.6v14H7z"), [(vec![[7.0, 5.0], [10.6, 5.0], [10.6, 19.0], [7.0, 19.0]], true)]);
        // Numbers may lean on each other.
        assert_eq!(lines("M16.5 10l4 4m0-4-4 4")[1].0, [[20.5, 10.0], [16.5, 14.0]]);
    }

    #[test]
    fn every_sign_stays_on_its_field() {
        use Icon::*;
        for icon in [
            Play, Pause, Next, Back, Stop, Close, Full, Queue, Look, Loud, Mute, Mic, Settings, Star, Add, Tv, Minimize, Maximize, Out, App, Clip, Shuffle,
            Repeat,
        ] {
            let all = lines(icon.path());
            assert!(!all.is_empty() && all.iter().all(|(line, _)| line.len() > 1), "{icon:?}");
            assert!(all.iter().flat_map(|(line, _)| line).flatten().all(|at| (0.0..=24.0).contains(at)), "{icon:?}: {all:?}");
        }
    }

    #[test]
    fn a_round_arc_is_round() {
        let points = arc([12.0, 4.0], [12.0, 20.0], 8.0, false, true);
        assert!(points.iter().all(|[x, y]| ((x - 12.0).hypot(y - 12.0) - 8.0).abs() < 0.01 && *x > 12.0));
    }
}
