//! Keep application frames in a V8 stack without including the worker
//! bundle or the launch directory. Operate on JS code units in place.
use super::utf16;

fn starts(line: &[u16], prefix: &[u8]) -> bool {
    line.len() >= prefix.len() && line.iter().zip(prefix).all(|(&u, &b)| u == u16::from(b))
}

fn runtime(place: &[u16], folder: &[u16]) -> bool {
    place.starts_with(folder)
        || starts(place, b"node:")
        || (place.len() == b"dui-runtime".len() && starts(place, b"dui-runtime"))
}

fn digits(line: &[u16]) -> Option<&[u16]> {
    let end = line.iter().rposition(|u| !(48..=57).contains(u))?;
    (line[end] == u16::from(b':') && end + 1 < line.len()).then_some(&line[..end])
}

// JavaScript whitespace, including the BOM, excluding NEXT LINE.
fn space(u: u16) -> bool {
    matches!(u,9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}

// The V8 source excerpt precedes the message. A long line can leave
// just indentation in the caret row, or no caret row at all.
fn excerpt(stack: &[u16], folder: &[u16]) -> usize {
    let mut lines = stack.split(|u| *u == 10);
    let header = lines.next().unwrap_or_default();
    let Some(place) = digits(header) else {
        return 0;
    };
    if place.first().is_none_or(|u| space(*u)) || !runtime(place, folder) {
        return 0;
    }
    let source = lines.next().unwrap_or_default();
    let marker = lines.next().unwrap_or_default();
    if !marker.iter().skip_while(|u| space(**u)).all(|u| *u == 94) {
        return 0;
    }
    let blank = lines.next() == Some(&[][..]);
    (header.len() + source.len() + marker.len() + 3 + usize::from(blank)).min(stack.len())
}

fn frame_place(frame: &[u16]) -> Option<&[u16]> {
    let line = frame.strip_suffix(&[41]).unwrap_or(frame);
    let frame = digits(digits(line)?)?;
    let place = if let Some(index) = frame.iter().rposition(|u| *u == 40) {
        &frame[index + 1..]
    } else if starts(frame, b"async ") {
        &frame[b"async ".len()..]
    } else {
        frame
    };
    (!place.contains(&41)).then_some(place)
}

fn filter(stack: &mut [u16], folder: &[u16]) -> usize {
    let first = excerpt(stack, folder);
    let mut read = stack.len();
    let mut write = read;
    let mut retained = false;
    let mut app = false;
    loop {
        let start = stack[first..read]
            .iter()
            .rposition(|u| *u == 10)
            .map_or(first, |i| first + i + 1);
        let line = &stack[start..read];
        let frame = starts(line, b"    at ");
        if frame {
            if let Some(place) = frame_place(&line[7..]) {
                app = !runtime(place, folder);
            } else if line.windows(8).any(|w| starts(w, b"eval at ")) {
                app = true;
            }
        }
        // An anonymous native frame inherits the owner of the next
        // located frame. Non-frame text belongs to the error message.
        if !frame || app {
            if retained {
                write -= 1;
                stack[write] = 10;
            }
            write -= read - start;
            stack.copy_within(start..read, write);
            retained = true;
        }
        if start == first {
            break;
        }
        read = start - 1;
    }
    stack.copy_within(write.., 0);
    stack.len() - write
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_application_stack(folder_len: usize) -> usize {
    utf16::edit(|input| {
        let Some((folder, stack)) = input.split_at_mut_checked(folder_len) else {
            return 0;
        };
        filter(stack, folder)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filtered(input: &str) -> String {
        let folder = "file:///worker/";
        utf16::write(&format!("{folder}{input}"));
        let n = folder.encode_utf16().count();
        let len = dui_application_stack(n);
        utf16::read(|data| String::from_utf16(&data[n..n + len]).expect("retained JS text"))
    }

    #[test]
    fn caller_owns_native_frames_and_nested_evaluation_survives() {
        let retained = "TypeError: no\n  such thing\n    at Array.map (<anonymous>)\n    at new Promise (<anonymous>)\n    at render (file:///app/assets/index.js:1:20)\n    at Array.forEach (<anonymous>)\n    at async file:///app/assets/index.js:3:1\n    at eval (eval at run (https://app.example/x.js:1:2), <anonymous>:1:1)";
        let mixed = retained.replace(
            "  such thing",
            "  such thing\n    at i (file:///worker/worker.js:2:9)",
        );
        let input = format!(
            "file:///worker/worker.js:2\nvar a=1;throw b;\n        ^\n\n{mixed}\n    at String (<anonymous>)\n    at async file:///worker/worker.js:9:9\n    at dui-runtime:4:4\n    at Script.runInContext (node:vm:149:12)"
        );
        assert_eq!(filtered(&input), retained);
    }

    #[test]
    fn application_excerpts_stay_and_truncated_worker_markers_do_not() {
        let input = "/app/index.html:3\nlet let = 1;\n    ^^^\n\nSyntaxError: let is disallowed";
        assert_eq!(filtered(input), input);
        for marker in [" ".repeat(1020), "  ^^".into(), String::new()] {
            let excerpt = format!(
                "dui-runtime:213\n{}\n{marker}\n\nTypeError: no",
                "x".repeat(65_536)
            );
            assert_eq!(filtered(&excerpt), "TypeError: no");
        }
        assert_eq!(filtered("node:vm:1\ninline\n^\nError: here"), "Error: here");
        assert_eq!(
            filtered("node:vm:1\ninline\ntext\nError"),
            "node:vm:1\ninline\ntext\nError"
        );
    }

    #[test]
    fn preserve_empty_lines_utf16_and_unknown_messages() {
        for text in [
            "",
            "\n",
            "\n\n",
            "Error: 😵\n\n",
            "Not a frame at node:x:0:0",
            "    at relative:2:1\n",
        ] {
            assert_eq!(filtered(text), text);
        }
        assert_eq!(filtered("    at node:internal:1:2"), "");
        assert_eq!(filtered("\n    at node:internal:1:2\n"), "\n");
        assert_eq!(filtered("error\n    at Array.map (<anonymous>)"), "error");
        let mut bad_utf16 = vec![0xd811, 10, 32, 0xdc60];
        let before = bad_utf16.clone();
        assert_eq!(filter(&mut bad_utf16, &[65]), 4);
        assert_eq!(before, bad_utf16);
        assert_eq!(dui_application_stack(usize::MAX), 0);
    }
}
