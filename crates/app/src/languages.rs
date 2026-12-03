//! Every language a track can be marked with, by name: the ISO 639-1
//! languages, with the codes Jellyfin gives a stream (`MediaStream.Language`
//! is ISO 639-2, in its bibliographic form — `ger`, `dut` — or its
//! terminology form — `deu`, `nld` — as the file says, and sometimes the
//! two-letter 639-1 code). The same list as Jellyfin's own
//! (`/Localization/Cultures`), so a language chosen here is one the server
//! can name; kept in Koi so Settings works before any server answers.
//!
//! Each entry: its English name, then its codes, the bibliographic 639-2
//! code first (what the config keeps), in alphabetical order of the names.

/// The languages, alphabetical by name: `(name, codes)`.
pub(crate) const ALL: &[(&str, &[&str])] = &[
    ("Abkhazian", &["abk", "ab"]),
    ("Afar", &["aar", "aa"]),
    ("Afrikaans", &["afr", "af"]),
    ("Akan", &["aka", "ak"]),
    ("Albanian", &["alb", "sqi", "sq"]),
    ("Amharic", &["amh", "am"]),
    ("Arabic", &["ara", "ar"]),
    ("Aragonese", &["arg", "an"]),
    ("Armenian", &["arm", "hye", "hy"]),
    ("Assamese", &["asm", "as"]),
    ("Avaric", &["ava", "av"]),
    ("Avestan", &["ave", "ae"]),
    ("Aymara", &["aym", "ay"]),
    ("Azerbaijani", &["aze", "az"]),
    ("Bambara", &["bam", "bm"]),
    ("Bashkir", &["bak", "ba"]),
    ("Basque", &["baq", "eus", "eu"]),
    ("Belarusian", &["bel", "be"]),
    ("Bengali", &["ben", "bn"]),
    ("Bislama", &["bis", "bi"]),
    ("Bosnian", &["bos", "bs"]),
    ("Breton", &["bre", "br"]),
    ("Bulgarian", &["bul", "bg"]),
    ("Burmese", &["bur", "mya", "my"]),
    ("Catalan", &["cat", "ca"]),
    ("Chamorro", &["cha", "ch"]),
    ("Chechen", &["che", "ce"]),
    ("Chichewa", &["nya", "ny"]),
    ("Chinese", &["chi", "zho", "zh"]),
    ("Church Slavic", &["chu", "cu"]),
    ("Chuvash", &["chv", "cv"]),
    ("Cornish", &["cor", "kw"]),
    ("Corsican", &["cos", "co"]),
    ("Cree", &["cre", "cr"]),
    ("Croatian", &["hrv", "hr"]),
    ("Czech", &["cze", "ces", "cs"]),
    ("Danish", &["dan", "da"]),
    ("Divehi", &["div", "dv"]),
    ("Dutch", &["dut", "nld", "nl"]),
    ("Dzongkha", &["dzo", "dz"]),
    ("English", &["eng", "en"]),
    ("Esperanto", &["epo", "eo"]),
    ("Estonian", &["est", "et"]),
    ("Ewe", &["ewe", "ee"]),
    ("Faroese", &["fao", "fo"]),
    ("Fijian", &["fij", "fj"]),
    ("Filipino", &["fil"]),
    ("Finnish", &["fin", "fi"]),
    ("French", &["fre", "fra", "fr"]),
    ("Fulah", &["ful", "ff"]),
    ("Galician", &["glg", "gl"]),
    ("Ganda", &["lug", "lg"]),
    ("Georgian", &["geo", "kat", "ka"]),
    ("German", &["ger", "deu", "de"]),
    ("Greek", &["gre", "ell", "el"]),
    ("Guarani", &["grn", "gn"]),
    ("Gujarati", &["guj", "gu"]),
    ("Haitian", &["hat", "ht"]),
    ("Hausa", &["hau", "ha"]),
    ("Hebrew", &["heb", "he"]),
    ("Herero", &["her", "hz"]),
    ("Hindi", &["hin", "hi"]),
    ("Hiri Motu", &["hmo", "ho"]),
    ("Hungarian", &["hun", "hu"]),
    ("Icelandic", &["ice", "isl", "is"]),
    ("Ido", &["ido", "io"]),
    ("Igbo", &["ibo", "ig"]),
    ("Indonesian", &["ind", "id"]),
    ("Interlingua", &["ina", "ia"]),
    ("Interlingue", &["ile", "ie"]),
    ("Inuktitut", &["iku", "iu"]),
    ("Inupiaq", &["ipk", "ik"]),
    ("Irish", &["gle", "ga"]),
    ("Italian", &["ita", "it"]),
    ("Japanese", &["jpn", "ja"]),
    ("Javanese", &["jav", "jv"]),
    ("Kalaallisut", &["kal", "kl"]),
    ("Kannada", &["kan", "kn"]),
    ("Kanuri", &["kau", "kr"]),
    ("Kashmiri", &["kas", "ks"]),
    ("Kazakh", &["kaz", "kk"]),
    ("Khmer", &["khm", "km"]),
    ("Kikuyu", &["kik", "ki"]),
    ("Kinyarwanda", &["kin", "rw"]),
    ("Kirghiz", &["kir", "ky"]),
    ("Komi", &["kom", "kv"]),
    ("Kongo", &["kon", "kg"]),
    ("Korean", &["kor", "ko"]),
    ("Kuanyama", &["kua", "kj"]),
    ("Kurdish", &["kur", "ku"]),
    ("Lao", &["lao", "lo"]),
    ("Latin", &["lat", "la"]),
    ("Latvian", &["lav", "lv"]),
    ("Limburgan", &["lim", "li"]),
    ("Lingala", &["lin", "ln"]),
    ("Lithuanian", &["lit", "lt"]),
    ("Luba-Katanga", &["lub", "lu"]),
    ("Luxembourgish", &["ltz", "lb"]),
    ("Macedonian", &["mac", "mkd", "mk"]),
    ("Malagasy", &["mlg", "mg"]),
    ("Malay", &["may", "msa", "ms"]),
    ("Malayalam", &["mal", "ml"]),
    ("Maltese", &["mlt", "mt"]),
    ("Manx", &["glv", "gv"]),
    ("Maori", &["mao", "mri", "mi"]),
    ("Marathi", &["mar", "mr"]),
    ("Marshallese", &["mah", "mh"]),
    ("Mongolian", &["mon", "mn"]),
    ("Nauru", &["nau", "na"]),
    ("Navajo", &["nav", "nv"]),
    ("Ndonga", &["ndo", "ng"]),
    ("Nepali", &["nep", "ne"]),
    ("North Ndebele", &["nde", "nd"]),
    ("Northern Sami", &["sme", "se"]),
    ("Norwegian", &["nor", "no"]),
    ("Norwegian Bokmål", &["nob", "nb"]),
    ("Norwegian Nynorsk", &["nno", "nn"]),
    ("Occitan", &["oci", "oc"]),
    ("Ojibwa", &["oji", "oj"]),
    ("Oriya", &["ori", "or"]),
    ("Oromo", &["orm", "om"]),
    ("Ossetian", &["oss", "os"]),
    ("Pali", &["pli", "pi"]),
    ("Pashto", &["pus", "ps"]),
    ("Persian", &["per", "fas", "fa"]),
    ("Polish", &["pol", "pl"]),
    ("Portuguese", &["por", "pt"]),
    ("Portuguese (Brazil)", &["pob", "pt-br"]),
    ("Punjabi", &["pan", "pa"]),
    ("Quechua", &["que", "qu"]),
    ("Romanian", &["rum", "ron", "ro"]),
    ("Romansh", &["roh", "rm"]),
    ("Rundi", &["run", "rn"]),
    ("Russian", &["rus", "ru"]),
    ("Samoan", &["smo", "sm"]),
    ("Sango", &["sag", "sg"]),
    ("Sanskrit", &["san", "sa"]),
    ("Sardinian", &["srd", "sc"]),
    ("Scottish Gaelic", &["gla", "gd"]),
    ("Serbian", &["srp", "sr"]),
    ("Shona", &["sna", "sn"]),
    ("Sichuan Yi", &["iii", "ii"]),
    ("Sindhi", &["snd", "sd"]),
    ("Sinhala", &["sin", "si"]),
    ("Slovak", &["slo", "slk", "sk"]),
    ("Slovenian", &["slv", "sl"]),
    ("Somali", &["som", "so"]),
    ("South Ndebele", &["nbl", "nr"]),
    ("Southern Sotho", &["sot", "st"]),
    ("Spanish", &["spa", "es"]),
    ("Sundanese", &["sun", "su"]),
    ("Swahili", &["swa", "sw"]),
    ("Swati", &["ssw", "ss"]),
    ("Swedish", &["swe", "sv"]),
    ("Tagalog", &["tgl", "tl"]),
    ("Tahitian", &["tah", "ty"]),
    ("Tajik", &["tgk", "tg"]),
    ("Tamil", &["tam", "ta"]),
    ("Tatar", &["tat", "tt"]),
    ("Telugu", &["tel", "te"]),
    ("Thai", &["tha", "th"]),
    ("Tibetan", &["tib", "bod", "bo"]),
    ("Tigrinya", &["tir", "ti"]),
    ("Tonga", &["ton", "to"]),
    ("Tsonga", &["tso", "ts"]),
    ("Tswana", &["tsn", "tn"]),
    ("Turkish", &["tur", "tr"]),
    ("Turkmen", &["tuk", "tk"]),
    ("Twi", &["twi", "tw"]),
    ("Uighur", &["uig", "ug"]),
    ("Ukrainian", &["ukr", "uk"]),
    ("Urdu", &["urd", "ur"]),
    ("Uzbek", &["uzb", "uz"]),
    ("Venda", &["ven", "ve"]),
    ("Vietnamese", &["vie", "vi"]),
    ("Volapük", &["vol", "vo"]),
    ("Walloon", &["wln", "wa"]),
    ("Welsh", &["wel", "cym", "cy"]),
    ("Western Frisian", &["fry", "fy"]),
    ("Wolof", &["wol", "wo"]),
    ("Xhosa", &["xho", "xh"]),
    ("Yiddish", &["yid", "yi"]),
    ("Yoruba", &["yor", "yo"]),
    ("Zhuang", &["zha", "za"]),
    ("Zulu", &["zul", "zu"]),
];

/// The place in [`ALL`] of the language a track or the config marks with
/// `code`, in any of its forms and any case.
pub(crate) fn position(code: &str) -> Option<usize> {
    let code = code.trim().to_ascii_lowercase();
    ALL.iter()
        .position(|(_, codes)| codes.contains(&code.as_str()))
}

/// The name of the language `code` marks, if it is one.
pub(crate) fn name(code: &str) -> Option<&'static str> {
    position(code)
        .and_then(|at| ALL.get(at))
        .map(|(name, _)| *name)
}

/// English's place: what the language setting starts at.
pub(crate) fn english() -> usize {
    position("eng").unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{ALL, name, position};

    /// The list is in order for the drop-down (typing a letter jumps by
    /// name), each code names one language, and either form of a code
    /// finds it.
    #[test]
    fn every_code_finds_its_one_language() {
        assert!(ALL.windows(2).all(|w| w[0].0 < w[1].0));
        let mut seen = std::collections::HashSet::new();
        for (_, codes) in ALL {
            for code in *codes {
                assert!(seen.insert(*code), "{code} is listed twice");
            }
        }
        assert_eq!(name("ger"), Some("German"));
        assert_eq!(name("DEU"), Some("German"));
        assert_eq!(name("pt-BR"), Some("Portuguese (Brazil)"));
        assert_eq!(position("xx"), None);
    }
}
