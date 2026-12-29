mod frame;
mod geometry;
mod image;
mod values;

/// Decide before capturing paint state. Argument tags describe original values
/// without coercion: undefined, finite number, non-finite number, string, other.
pub(crate) fn ignored(operation: &str, args: &[u8]) -> bool {
    const UNDEFINED: u8 = 0;
    const FINITE: u8 = 1;
    const NONFINITE: u8 = 2;
    const STRING: u8 = 3;

    let coordinates = match operation {
        "measureText"
        | "getLineDash"
        | "getTransform"
        | "getContextAttributes"
        | "isContextLost"
        | "createLinearGradient"
        | "createRadialGradient"
        | "createConicGradient"
        | "createPattern"
        | "createImageData"
        | "getImageData"
        | "isPointInPath"
        | "isPointInStroke"
        | "scrollPathIntoView" => return true,
        "clearRect" | "fillRect" | "strokeRect" if args.len() == 4 => args,
        "fillText" | "strokeText" => match args {
            [FINITE | NONFINITE | STRING, _, _, UNDEFINED] => &args[1..3],
            [FINITE | NONFINITE | STRING, _, _] | [FINITE | NONFINITE | STRING, _, _, _] => {
                &args[1..]
            }
            _ => return false,
        },
        _ => return false,
    };
    coordinates.contains(&NONFINITE)
        && coordinates
            .iter()
            .all(|&tag| matches!(tag, FINITE | NONFINITE))
}

#[cfg(test)]
mod tests {
    use super::ignored;

    #[test]
    fn non_painting_operations_ignore_any_arguments() {
        for name in [
            "measureText",
            "getLineDash",
            "getTransform",
            "getContextAttributes",
            "isContextLost",
            "createLinearGradient",
            "createRadialGradient",
            "createConicGradient",
            "createPattern",
            "createImageData",
            "getImageData",
            "isPointInPath",
            "isPointInStroke",
            "scrollPathIntoView",
        ] {
            assert!(ignored(name, &[]), "{name}");
            assert!(ignored(name, &[4, 3, 0]), "{name}");
        }
        for name in [
            "",
            "unknown",
            "filltext",
            "moveTo",
            "rect",
            "drawImage",
            "setLineDash",
        ] {
            assert!(!ignored(name, &[2, 1, 1, 1]), "{name}");
        }
    }

    #[test]
    fn rectangles_require_four_numeric_arguments() {
        for name in ["clearRect", "fillRect", "strokeRect"] {
            for i in 0..4 {
                let mut args = [1; 4];
                args[i] = 2;
                assert!(ignored(name, &args));
            }
            for args in [
                &[2, 1, 1][..],
                &[2, 1, 1, 1, 1],
                &[1; 4],
                &[2, 3, 1, 1],
                &[0, 1, 2, 1],
                &[2, 1, 1, 4],
            ] {
                assert!(!ignored(name, args), "{name} {args:?}");
            }
        }
    }

    #[test]
    fn text_checks_coordinates_and_optional_width_but_not_label_finiteness() {
        for name in ["fillText", "strokeText"] {
            for label in [1, 2, 3] {
                assert!(ignored(name, &[label, 2, 1]));
                assert!(ignored(name, &[label, 1, 2, 0]));
                assert!(ignored(name, &[label, 1, 1, 2]));
                assert!(!ignored(name, &[label, 1, 1, 0]));
            }
            for args in [
                &[3, 2][..],
                &[3, 2, 1, 0, 1],
                &[0, 2, 1],
                &[4, 2, 1],
                &[3, 2, 0],
                &[3, 1, 2, 4],
                &[3, 3, 2],
                &[3, 2, 255],
            ] {
                assert!(!ignored(name, args), "{name} {args:?}");
            }
        }
    }
}
