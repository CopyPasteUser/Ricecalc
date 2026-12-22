//! Tiny string table: English text is the key, German is looked up.
//! German uses the formal "Sie".
use crate::config::Language;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub fn resolve(setting: Language) -> Self {
        Self::resolve_with(setting, |k| std::env::var(k).ok())
    }

    pub fn resolve_with(setting: Language, var: impl Fn(&str) -> Option<String>) -> Self {
        match setting {
            Language::English => Self::En,
            Language::German => Self::De,
            Language::Auto => {
                let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
                    .iter()
                    .find_map(|k| var(k).filter(|v| !v.is_empty()))
                    .unwrap_or_default();
                if locale.to_ascii_lowercase().starts_with("de") {
                    Self::De
                } else {
                    Self::En
                }
            }
        }
    }
}

pub fn tr(lang: Lang, key: &str) -> &str {
    if lang == Lang::En {
        return key;
    }
    German
        .iter()
        .find(|(en, _)| *en == key)
        .map_or(key, |(_, de)| de)
}

pub fn shortcut_label(shortcut: &str, german: bool) -> String {
    if !german {
        return shortcut.to_owned();
    }
    shortcut
        .replace("Ctrl", "Strg")
        .replace("Shift", "Umschalt")
        .replace("Del", "Entf")
}

pub fn has_german(key: &str) -> bool {
    German.iter().any(|(en, _)| *en == key)
}

#[allow(non_upper_case_globals)]
static German: &[(&str, &str)] = &[
    ("Edit", "Bearbeiten"),
    ("View", "Ansicht"),
    ("Help", "Hilfe"),
    ("Standard", "Standard"),
    ("Scientific", "Wissenschaftlich"),
    ("History", "Verlauf"),
    ("Result", "Ergebnis"),
    ("Clear history", "Verlauf löschen"),
    ("No history yet.", "Noch kein Verlauf."),
    ("Copy", "Kopieren"),
    ("Paste", "Einfügen"),
    ("Copied to clipboard.", "In die Zwischenablage kopiert."),
    (
        "Nothing numeric in clipboard.",
        "Kein Zahlenwert in der Zwischenablage.",
    ),
    ("Skin", "Darstellung"),
    ("Appearance", "Erscheinungsbild"),
    (
        "Automatic (follow desktop)",
        "Automatisch (folgt dem Desktop)",
    ),
    ("Light", "Hell"),
    ("Dark", "Dunkel"),
    ("Language", "Sprache"),
    ("Automatic", "Automatisch"),
    ("English", "Englisch"),
    ("German", "Deutsch"),
    ("Windows 10", "Windows 10"),
    ("Luna", "Luna"),
    ("Mac", "Mac"),
    ("Phantom", "Phantom"),
    ("System (follow rice)", "System (folgt dem Rice)"),
    ("More", "Mehr"),
    ("About RiceCalc", "Über RiceCalc"),
    ("Keyboard shortcuts", "Tastenkürzel"),
    ("Quit", "Beenden"),
    ("Close", "Schließen"),
    ("OK", "OK"),
    ("Memory is empty", "Speicher ist leer"),
    ("Memory clear", "Speicher löschen"),
    ("Memory recall", "Speicher abrufen"),
    ("Memory store", "Im Speicher ablegen"),
    ("Memory add", "Zum Speicher addieren"),
    ("Memory subtract", "Vom Speicher subtrahieren"),
    ("Clear entry", "Eingabe löschen"),
    ("Clear all", "Alles löschen"),
    ("Backspace", "Rücktaste"),
    ("Equals", "Gleich"),
    ("Negate", "Vorzeichen wechseln"),
    ("Percent", "Prozent"),
    ("Reciprocal", "Kehrwert"),
    ("Square", "Quadrat"),
    ("Square root", "Quadratwurzel"),
    ("Degrees / Radians", "Grad / Bogenmaß"),
    ("Cannot divide by zero", "Division durch Null nicht möglich"),
    ("Invalid input", "Ungültige Eingabe"),
    ("Overflow", "Überlauf"),
    (
        "A small riceable calculator for RiceBowl.",
        "Ein kleiner, riceable Taschenrechner für RiceBowl.",
    ),
    (
        "The Luna skin has no dark variant, like Windows XP.",
        "Die Luna-Darstellung hat wie Windows XP keine dunkle Variante.",
    ),
    ("Toggle history", "Verlauf ein-/ausblenden"),
    ("Standard mode", "Standard-Modus"),
    ("Scientific mode", "Wissenschaftlicher Modus"),
    (
        "Enter digits and operators",
        "Ziffern und Operatoren eingeben",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_checks_duplicates() {
        assert_eq!(tr(Lang::De, "History"), "Verlauf");
        assert_eq!(tr(Lang::En, "History"), "History");
        let mut keys: Vec<_> = German.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len());
    }

    #[test]
    fn german_shortcut_labels() {
        assert_eq!(shortcut_label("Ctrl+Shift+C", true), "Strg+Umschalt+C");
        assert_eq!(shortcut_label("Del", true), "Entf");
    }
}
