//! The headers of a request by its destination.

pub fn request_headers(destination: &str) -> [(&'static str, &str); 3] {
    let accept = match destination {
        "document" => "text/html,application/xhtml+xml",
        "style" => "text/css,*/*;q=0.1",
        "image" => "image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5",
        _ => "*/*",
    };
    [
        ("accept", accept),
        ("sec-fetch-dest", destination),
        ("user-agent", "dui"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_destinations_keep_their_own_accept_values() {
        for (destination, expected) in [
            ("document", "text/html,application/xhtml+xml"),
            ("style", "text/css,*/*;q=0.1"),
            ("image", "image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5"),
            ("font", "*/*"),
            ("script", "*/*"),
            ("Style", "*/*"),
        ] {
            assert_eq!(
                request_headers(destination),
                [
                    ("accept", expected),
                    ("sec-fetch-dest", destination),
                    ("user-agent", "dui")
                ]
            );
        }
    }
}
