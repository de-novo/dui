use std::io::{self, BufRead};
use taffy::prelude::*;

fn main() {
    for input in io::stdin().lock().lines() {
        let line = input.unwrap();
        let args: Vec<f32> = line
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect();
        let (width, gap, mode, wide, round) =
            (args[0], args[1], args[2] as u8, args[3] > 0., args[4] > 0.);
        let mut tree = TaffyTree::<()>::new();
        if !round {
            tree.disable_rounding();
        }
        let cols = match mode {
            0 => vec![fr(1.), fr(2.), fr(1.)],
            1 => vec![length(72.5), fr(1.), fr(2.)],
            _ => vec![percent(0.25), fr(2.), fr(1.)],
        };
        let mut ids = Vec::new();
        for i in 0..5 {
            let mut style = Style {
                size: Size {
                    width: auto(),
                    height: length(21. + i as f32 * 2.),
                },
                ..Default::default()
            };
            if i == 0 && wide {
                style.grid_column = Line {
                    start: auto(),
                    end: span(2),
                };
            }
            ids.push(tree.new_leaf(style).unwrap());
        }
        let root = tree
            .new_with_children(
                Style {
                    display: Display::Grid,
                    size: Size {
                        width: length(width),
                        height: auto(),
                    },
                    grid_template_columns: cols,
                    gap: Size {
                        width: length(gap),
                        height: length(gap),
                    },
                    ..Default::default()
                },
                &ids,
            )
            .unwrap();
        tree.compute_layout(root, Size::MAX_CONTENT).unwrap();
        let mut vals = Vec::new();
        for node in ids {
            let b = tree.layout(node).unwrap();
            vals.extend([b.location.x, b.location.y, b.size.width, b.size.height]);
        }
        println!(
            "{}",
            vals.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}
