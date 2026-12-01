//! Replays the inputs of `examples/scenario.txt` through the public API and requires the
//! regenerated transcript to equal the file.

#![cfg(feature = "geometry")]

use core::{array::from_fn, fmt::Write};
use std::fs;

use rectgrid::{
    BBox, Error, IncrementFunction, Px, RectGrid, Unit, corner_test, drag_resize, drag_translate,
    geometry::{Circle, as_on_circle},
    snap_bbox_to_unit, snap_point_to_unit,
};

const TRANSCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/scenario.txt");
const INDENT: &str = "    ";

struct Drag {
    target:  usize,
    corner:  Option<[Option<bool>; 2]>,
    offset:  [Px; 2],
    pointer: [Px; 2],
}

struct State {
    grid:      RectGrid<2>,
    boxes:     Vec<BBox<2>>,
    zone:      Circle<2>,
    extend:    f64,
    threshold: f64,
    snap:      f64,
    drag:      Option<Drag>,
}

impl State {
    fn new() -> Self {
        Self {
            grid:      RectGrid::new(
                [Px::new(0.0); 2],
                [IncrementFunction::Scale(1.0), IncrementFunction::Scale(1.0)],
            )
            .unwrap(),
            boxes:     Vec::new(),
            zone:      Circle { center: [Unit::new(0.0); 2], radius: Unit::new(0.0) },
            extend:    0.0,
            threshold: 0.0,
            snap:      0.0,
            drag:      None,
        }
    }

    fn run(&mut self, line: &str) -> Vec<String> {
        let mut words = line.split_whitespace();
        let verb = words.next().unwrap();
        let values: Vec<f64> = words.map(|word| word.parse().unwrap()).collect();
        match verb {
            "origin" => {
                self.grid.origin = [Px::new(values[0]), Px::new(values[1])];
                vec![]
            }
            "scale" => {
                let definition = IncrementFunction::Scale(values[1]);
                match self.grid.set_definition(definition, values[0] as usize) {
                    Ok(()) => vec![],
                    Err(error) => vec![format_error(error)],
                }
            }
            "box" => {
                self.boxes.push(BBox::new(
                    [Unit::new(values[0]), Unit::new(values[1])],
                    [Unit::new(values[2]), Unit::new(values[3])],
                ));
                vec![]
            }
            "circle" => {
                self.zone = Circle {
                    center: [Unit::new(values[0]), Unit::new(values[1])],
                    radius: Unit::new(values[2]),
                };
                vec![]
            }
            "extend" => {
                self.extend = values[0];
                vec![]
            }
            "threshold" => {
                self.threshold = values[0];
                vec![]
            }
            "snap" => {
                self.snap = values[0];
                vec![]
            }
            "layout" => self.layout(),
            "down" => self.down([Px::new(values[0]), Px::new(values[1])]),
            "move" => self.drag([Px::new(values[0]), Px::new(values[1])]),
            "up" => self.up(),
            other => panic!("unknown verb: {other}"),
        }
    }

    fn layout(&self) -> Vec<String> {
        self.boxes.iter().enumerate().map(|(i, bx)| format!("{i} {}", self.describe(bx))).collect()
    }

    fn down(&mut self, pointer: [Px; 2]) -> Vec<String> {
        let extend = Some(([Unit::new(-self.extend); 2], [Unit::new(self.extend); 2]));
        let Some(target) = self.grid.hit_test(pointer, &self.boxes, extend) else {
            self.drag = None;
            return vec![String::from("hit none")];
        };
        let bx = &self.boxes[target];
        let corner = corner_test(&self.grid, pointer, bx, self.threshold, extend).1;
        let base: [Px; 2] = from_fn(|d| self.grid.unit_to_px(d, &bx.base()[d]).unwrap());
        let offset = self.grid.offset(pointer, base);
        self.drag = Some(Drag { target, corner, offset, pointer });
        vec![format!(
            "hit {target} corner {} offset {:.3} {:.3}",
            format_corner(corner),
            offset[0].get(),
            offset[1].get()
        )]
    }

    fn drag(&mut self, pointer: [Px; 2]) -> Vec<String> {
        let Some(drag) = self.drag.as_mut() else {
            return vec![];
        };
        drag.pointer = pointer;
        let bx = self.boxes[drag.target];
        if let Some(corner) = drag.corner {
            return match drag_resize(&self.grid, pointer, &bx, corner) {
                Ok(resized) => {
                    self.boxes[drag.target] = resized;
                    vec![format!("resize {}", self.describe(&resized)), self.zone(&resized)]
                }
                Err(error) => vec![format_error(error)],
            };
        }
        let px = drag_translate(&self.grid, pointer, drag.offset);
        let translate = format!("translate {:.3} {:.3}", px[0].get(), px[1].get());
        if !bx.has_size() {
            return vec![translate];
        }
        let global: [Px; 2] = from_fn(|d| px[d] + self.grid.origin[d]);
        match self.grid.point_to_unit(global) {
            [Ok(x), Ok(y)] => vec![translate, self.zone(&BBox::new([x, y], bx.offset()))],
            [Err(error), _] | [_, Err(error)] => vec![translate, format_error(error)],
        }
    }

    fn up(&mut self) -> Vec<String> {
        let Some(drag) = self.drag.take() else {
            return vec![];
        };
        let bx = self.boxes[drag.target];
        let snapped = match drag.corner {
            Some(_) => Ok(bx),
            None if bx.has_size() => snap_bbox_to_unit(
                &self.grid,
                drag.pointer,
                drag.offset,
                &bx,
                Some([Unit::new(self.snap); 2]),
            ),
            None => {
                snap_point_to_unit(&self.grid, drag.pointer, drag.offset, [Unit::new(self.snap); 2])
            }
        };
        match snapped {
            Ok(snapped) => {
                self.boxes[drag.target] = snapped;
                vec![format!("place {}", self.describe(&snapped))]
            }
            Err(error) => vec![format_error(error)],
        }
    }

    fn zone(&self, bx: &BBox<2>) -> String {
        let nearest: [Unit; 2] = from_fn(|d| {
            let near = bx.base()[d].get();
            let far = near + bx.offset()[d].get();
            Unit::new(self.zone.center[d].get().clamp(near, far))
        });
        match as_on_circle(nearest, Circle { center: self.zone.center, radius: self.zone.radius }) {
            Ok(on) => format!("zone {:.3}", on.signed_distance.get()),
            Err(error) => format_error(error),
        }
    }

    fn describe(&self, bx: &BBox<2>) -> String {
        let mut text = format!(
            "unit {:.3} {:.3} {:.3} {:.3} px",
            bx.base()[0].get(),
            bx.base()[1].get(),
            bx.offset()[0].get(),
            bx.offset()[1].get()
        );
        for axis in self.grid.box_as_px(&[*bx])[0].iter() {
            match axis {
                Ok((base, size)) => write!(text, " {:.3} {:.3}", base.get(), size.get()).unwrap(),
                Err(error) => write!(text, " {error:?}").unwrap(),
            }
        }
        text
    }
}

fn format_corner(corner: Option<[Option<bool>; 2]>) -> String {
    let Some(corner) = corner else {
        return String::from("none");
    };
    corner
        .iter()
        .map(|side| match side {
            Some(true) => "base",
            Some(false) => "far",
            None => "-",
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn format_error(error: Error) -> String {
    format!("error {error:?}")
}

fn replay(transcript: &str) -> String {
    let inputs: Vec<&str> =
        transcript.lines().filter(|line| !line.is_empty() && !line.starts_with(INDENT)).collect();
    let setup: Vec<&str> =
        inputs.iter().copied().take_while(|line| !line.starts_with("scenario ")).collect();
    let mut state = State::new();
    let mut output = String::new();
    for line in inputs {
        if line.starts_with("scenario ") {
            state = State::new();
            for setup_line in &setup {
                state.run(setup_line);
            }
            output.push('\n');
            writeln!(output, "{line}").unwrap();
            continue;
        }
        writeln!(output, "{line}").unwrap();
        for result in state.run(line) {
            writeln!(output, "{INDENT}{result}").unwrap();
        }
    }
    output
}

#[test]
fn scenarios_reproduce_the_recorded_transcript() {
    let transcript = fs::read_to_string(TRANSCRIPT).unwrap();
    assert_eq!(replay(&transcript), transcript);
}
