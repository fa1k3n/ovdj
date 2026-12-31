//! QR codes (#764), drawn here so that OV DJ Web, OV DJ Desktop and a box's display show the same one. No I/O.

use qrcodegen::{QrCode, QrCodeEcc};

/// The code as rows of 0 (light) and 1 (dark), without the light edge of 4 that it must be shown with. None: the text is too long for one.
pub fn rows(text: &str) -> Option<Vec<String>> {
    let qr = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    Some((0..qr.size()).map(|y| (0..qr.size()).map(|x| if qr.get_module(x, y) { '1' } else { '0' }).collect()).collect())
}

/// What a phone's camera takes for "join this Wi-Fi".
pub fn wifi(name: &str, password: &str) -> String {
    let plain = |s: &str| {
        s.chars().fold(String::new(), |mut out, c| {
            if matches!(c, '\\' | ';' | ',' | '"' | ':') {
                out.push('\\');
            }
            out.push(c);
            out
        })
    };
    format!("WIFI:T:WPA;S:{};P:{};;", plain(name), plain(password))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-233.
    #[test]
    fn a_pairing_link_is_25_modules_on_every_network_so_that_the_display_can_show_it() {
        for link in ["HTTP://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC", "HTTPS://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC"] {
            let q = rows(link).unwrap();
            assert_eq!(q.len(), 25, "{link}");
            assert!(q.iter().all(|r| r.len() == 25 && r.chars().all(|c| c == '0' || c == '1')));
            assert!(q[0].starts_with("11111110") && q[0].ends_with("01111111") && q[24].starts_with("11111110"), "its three corners");
        }
        assert_eq!(rows(&"x".repeat(4000)), None);
    }

    /// Requirements: RP-233.
    #[test]
    fn the_signs_that_mean_something_in_a_wifi_code_are_told_apart() {
        assert_eq!(wifi("OV DJ", "wkmfr-tbqzd-hnxya"), "WIFI:T:WPA;S:OV DJ;P:wkmfr-tbqzd-hnxya;;");
        assert_eq!(wifi(r#"a;b:"c""#, r"d\e,f12"), r#"WIFI:T:WPA;S:a\;b\:\"c\";P:d\\e\,f12;;"#);
    }
}
