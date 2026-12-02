//! Exact Unicode full case-folding (`str.casefold()` parity with Python / `wilson_borba_api`).

/// Returns the Unicode C+F case-folded form of `input`.
pub fn casefold(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\u{13A0}'..='\u{13F5}' => out.push(ch),
            '\u{AB70}'..='\u{ABBF}' => {
                if let Some(mapped) = char::from_u32(ch as u32 - (0xAB70 - 0x13A0)) {
                    out.push(mapped);
                } else {
                    out.push(ch);
                }
            }
            '\u{00B5}' => out.push_str("\u{03BC}"),
            '\u{00DF}' => out.push_str("ss"),
            '\u{0149}' => out.push_str("\u{02BC}n"),
            '\u{017F}' => out.push_str("s"),
            '\u{01F0}' => out.push_str("j\u{030C}"),
            '\u{0345}' => out.push_str("\u{03B9}"),
            '\u{0390}' => out.push_str("\u{03B9}\u{0308}\u{0301}"),
            '\u{03B0}' => out.push_str("\u{03C5}\u{0308}\u{0301}"),
            '\u{03C2}' => out.push_str("\u{03C3}"),
            '\u{03D0}' => out.push_str("\u{03B2}"),
            '\u{03D1}' => out.push_str("\u{03B8}"),
            '\u{03D5}' => out.push_str("\u{03C6}"),
            '\u{03D6}' => out.push_str("\u{03C0}"),
            '\u{03F0}' => out.push_str("\u{03BA}"),
            '\u{03F1}' => out.push_str("\u{03C1}"),
            '\u{03F5}' => out.push_str("\u{03B5}"),
            '\u{0587}' => out.push_str("\u{0565}\u{0582}"),
            '\u{13F8}' => out.push_str("\u{13F0}"),
            '\u{13F9}' => out.push_str("\u{13F1}"),
            '\u{13FA}' => out.push_str("\u{13F2}"),
            '\u{13FB}' => out.push_str("\u{13F3}"),
            '\u{13FC}' => out.push_str("\u{13F4}"),
            '\u{13FD}' => out.push_str("\u{13F5}"),
            '\u{1C80}' => out.push_str("\u{0432}"),
            '\u{1C81}' => out.push_str("\u{0434}"),
            '\u{1C82}' => out.push_str("\u{043E}"),
            '\u{1C83}' => out.push_str("\u{0441}"),
            '\u{1C84}' => out.push_str("\u{0442}"),
            '\u{1C85}' => out.push_str("\u{0442}"),
            '\u{1C86}' => out.push_str("\u{044A}"),
            '\u{1C87}' => out.push_str("\u{0463}"),
            '\u{1C88}' => out.push_str("\u{A64B}"),
            '\u{1E96}' => out.push_str("h\u{0331}"),
            '\u{1E97}' => out.push_str("t\u{0308}"),
            '\u{1E98}' => out.push_str("w\u{030A}"),
            '\u{1E99}' => out.push_str("y\u{030A}"),
            '\u{1E9A}' => out.push_str("a\u{02BE}"),
            '\u{1E9B}' => out.push_str("\u{1E61}"),
            '\u{1E9E}' => out.push_str("ss"),
            '\u{1F50}' => out.push_str("\u{03C5}\u{0313}"),
            '\u{1F52}' => out.push_str("\u{03C5}\u{0313}\u{0300}"),
            '\u{1F54}' => out.push_str("\u{03C5}\u{0313}\u{0301}"),
            '\u{1F56}' => out.push_str("\u{03C5}\u{0313}\u{0342}"),
            '\u{1F80}' => out.push_str("\u{1F00}\u{03B9}"),
            '\u{1F81}' => out.push_str("\u{1F01}\u{03B9}"),
            '\u{1F82}' => out.push_str("\u{1F02}\u{03B9}"),
            '\u{1F83}' => out.push_str("\u{1F03}\u{03B9}"),
            '\u{1F84}' => out.push_str("\u{1F04}\u{03B9}"),
            '\u{1F85}' => out.push_str("\u{1F05}\u{03B9}"),
            '\u{1F86}' => out.push_str("\u{1F06}\u{03B9}"),
            '\u{1F87}' => out.push_str("\u{1F07}\u{03B9}"),
            '\u{1F88}' => out.push_str("\u{1F00}\u{03B9}"),
            '\u{1F89}' => out.push_str("\u{1F01}\u{03B9}"),
            '\u{1F8A}' => out.push_str("\u{1F02}\u{03B9}"),
            '\u{1F8B}' => out.push_str("\u{1F03}\u{03B9}"),
            '\u{1F8C}' => out.push_str("\u{1F04}\u{03B9}"),
            '\u{1F8D}' => out.push_str("\u{1F05}\u{03B9}"),
            '\u{1F8E}' => out.push_str("\u{1F06}\u{03B9}"),
            '\u{1F8F}' => out.push_str("\u{1F07}\u{03B9}"),
            '\u{1F90}' => out.push_str("\u{1F20}\u{03B9}"),
            '\u{1F91}' => out.push_str("\u{1F21}\u{03B9}"),
            '\u{1F92}' => out.push_str("\u{1F22}\u{03B9}"),
            '\u{1F93}' => out.push_str("\u{1F23}\u{03B9}"),
            '\u{1F94}' => out.push_str("\u{1F24}\u{03B9}"),
            '\u{1F95}' => out.push_str("\u{1F25}\u{03B9}"),
            '\u{1F96}' => out.push_str("\u{1F26}\u{03B9}"),
            '\u{1F97}' => out.push_str("\u{1F27}\u{03B9}"),
            '\u{1F98}' => out.push_str("\u{1F20}\u{03B9}"),
            '\u{1F99}' => out.push_str("\u{1F21}\u{03B9}"),
            '\u{1F9A}' => out.push_str("\u{1F22}\u{03B9}"),
            '\u{1F9B}' => out.push_str("\u{1F23}\u{03B9}"),
            '\u{1F9C}' => out.push_str("\u{1F24}\u{03B9}"),
            '\u{1F9D}' => out.push_str("\u{1F25}\u{03B9}"),
            '\u{1F9E}' => out.push_str("\u{1F26}\u{03B9}"),
            '\u{1F9F}' => out.push_str("\u{1F27}\u{03B9}"),
            '\u{1FA0}' => out.push_str("\u{1F60}\u{03B9}"),
            '\u{1FA1}' => out.push_str("\u{1F61}\u{03B9}"),
            '\u{1FA2}' => out.push_str("\u{1F62}\u{03B9}"),
            '\u{1FA3}' => out.push_str("\u{1F63}\u{03B9}"),
            '\u{1FA4}' => out.push_str("\u{1F64}\u{03B9}"),
            '\u{1FA5}' => out.push_str("\u{1F65}\u{03B9}"),
            '\u{1FA6}' => out.push_str("\u{1F66}\u{03B9}"),
            '\u{1FA7}' => out.push_str("\u{1F67}\u{03B9}"),
            '\u{1FA8}' => out.push_str("\u{1F60}\u{03B9}"),
            '\u{1FA9}' => out.push_str("\u{1F61}\u{03B9}"),
            '\u{1FAA}' => out.push_str("\u{1F62}\u{03B9}"),
            '\u{1FAB}' => out.push_str("\u{1F63}\u{03B9}"),
            '\u{1FAC}' => out.push_str("\u{1F64}\u{03B9}"),
            '\u{1FAD}' => out.push_str("\u{1F65}\u{03B9}"),
            '\u{1FAE}' => out.push_str("\u{1F66}\u{03B9}"),
            '\u{1FAF}' => out.push_str("\u{1F67}\u{03B9}"),
            '\u{1FB2}' => out.push_str("\u{1F70}\u{03B9}"),
            '\u{1FB3}' => out.push_str("\u{03B1}\u{03B9}"),
            '\u{1FB4}' => out.push_str("\u{03AC}\u{03B9}"),
            '\u{1FB6}' => out.push_str("\u{03B1}\u{0342}"),
            '\u{1FB7}' => out.push_str("\u{03B1}\u{0342}\u{03B9}"),
            '\u{1FBC}' => out.push_str("\u{03B1}\u{03B9}"),
            '\u{1FBE}' => out.push_str("\u{03B9}"),
            '\u{1FC2}' => out.push_str("\u{1F74}\u{03B9}"),
            '\u{1FC3}' => out.push_str("\u{03B7}\u{03B9}"),
            '\u{1FC4}' => out.push_str("\u{03AE}\u{03B9}"),
            '\u{1FC6}' => out.push_str("\u{03B7}\u{0342}"),
            '\u{1FC7}' => out.push_str("\u{03B7}\u{0342}\u{03B9}"),
            '\u{1FCC}' => out.push_str("\u{03B7}\u{03B9}"),
            '\u{1FD2}' => out.push_str("\u{03B9}\u{0308}\u{0300}"),
            '\u{1FD3}' => out.push_str("\u{03B9}\u{0308}\u{0301}"),
            '\u{1FD6}' => out.push_str("\u{03B9}\u{0342}"),
            '\u{1FD7}' => out.push_str("\u{03B9}\u{0308}\u{0342}"),
            '\u{1FE2}' => out.push_str("\u{03C5}\u{0308}\u{0300}"),
            '\u{1FE3}' => out.push_str("\u{03C5}\u{0308}\u{0301}"),
            '\u{1FE4}' => out.push_str("\u{03C1}\u{0313}"),
            '\u{1FE6}' => out.push_str("\u{03C5}\u{0342}"),
            '\u{1FE7}' => out.push_str("\u{03C5}\u{0308}\u{0342}"),
            '\u{1FF2}' => out.push_str("\u{1F7C}\u{03B9}"),
            '\u{1FF3}' => out.push_str("\u{03C9}\u{03B9}"),
            '\u{1FF4}' => out.push_str("\u{03CE}\u{03B9}"),
            '\u{1FF6}' => out.push_str("\u{03C9}\u{0342}"),
            '\u{1FF7}' => out.push_str("\u{03C9}\u{0342}\u{03B9}"),
            '\u{1FFC}' => out.push_str("\u{03C9}\u{03B9}"),
            '\u{FB00}' => out.push_str("ff"),
            '\u{FB01}' => out.push_str("fi"),
            '\u{FB02}' => out.push_str("fl"),
            '\u{FB03}' => out.push_str("ffi"),
            '\u{FB04}' => out.push_str("ffl"),
            '\u{FB05}' => out.push_str("st"),
            '\u{FB06}' => out.push_str("st"),
            '\u{FB13}' => out.push_str("\u{0574}\u{0576}"),
            '\u{FB14}' => out.push_str("\u{0574}\u{0565}"),
            '\u{FB15}' => out.push_str("\u{0574}\u{056B}"),
            '\u{FB16}' => out.push_str("\u{057E}\u{0576}"),
            '\u{FB17}' => out.push_str("\u{0574}\u{056D}"),
            _ => {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::casefold;

    #[test]
    fn matches_python_casefold_for_unicode_equivalents() {
        assert_eq!(casefold("Straße"), "strasse");
        assert_eq!(casefold("STRASSE"), "strasse");
        assert_eq!(casefold("GROẞE"), "grosse");
        assert_eq!(casefold("Σίσυφος"), "σίσυφοσ");
        assert_eq!(casefold("µ"), "μ");
        assert_eq!(casefold("İ"), "i\u{0307}");
    }
}
