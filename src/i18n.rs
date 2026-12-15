//! i18n infrastructure for Herdr (phase 1: CLI + key strings).
//!
//! The translation dictionary lives in `i18n/translations.toml`: every key
//! with all languages side by side, embedded into the binary at build time.
//! Per-language override files under `i18n/` next to `config.toml` still apply
//! on top. Languages fall back to English for missing keys, and English falls
//! back to the key itself. The active language is resolved from the environment
//! (`HERDR_LANG`, then `LC_ALL`, `LC_MESSAGES`, `LANG`) or from the persisted
//! config via [`apply_language`].

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Supported languages.
///
/// To add a new language, see `i18n/README.md` ("How to add a new language").
/// Keep enum variants, [`Language::ALL`], [`LANGUAGE_META`], and [`LINGUISTS`]
/// in the same order.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Deserialize, serde::Serialize,
)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ru")]
    Russian,
    #[serde(rename = "uk")]
    Ukrainian,
    #[serde(rename = "pl")]
    Polish,
    #[serde(rename = "be")]
    Belarusian,
}

#[derive(Debug, Clone, Copy)]
enum PluralRule {
    /// English: 1 is one, everything else is other.
    EnglishLike,
    /// Russian/Ukrainian/Belarusian: 1/21... one; 2-4/22-24... few; rest many.
    Slavic,
    /// Polish: 1 is one; 2-4/22-24... few (except 12-14); rest many.
    Polish,
}

impl PluralRule {
    fn category(self, count: u64) -> PluralCategory {
        let last_digit = count % 10;
        let last_two = count % 100;
        match self {
            Self::EnglishLike => {
                if count == 1 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            Self::Slavic => {
                if last_digit == 1 && last_two != 11 {
                    PluralCategory::One
                } else if (2..=4).contains(&last_digit) && !(12..=14).contains(&last_two) {
                    PluralCategory::Few
                } else {
                    PluralCategory::Many
                }
            }
            Self::Polish => {
                if count == 1 {
                    PluralCategory::One
                } else if (2..=4).contains(&last_digit) && !(12..=14).contains(&last_two) {
                    PluralCategory::Few
                } else {
                    PluralCategory::Many
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct LanguageMeta {
    code: &'static str,
    plural: PluralRule,
}

/// Central language metadata table. Adding a language is mechanical: add one
/// entry here and keep it in sync with [`Language::ALL`] and [`LINGUISTS`].
const LANGUAGE_META: [LanguageMeta; 5] = [
    LanguageMeta {
        code: "en",
        plural: PluralRule::EnglishLike,
    },
    LanguageMeta {
        code: "ru",
        plural: PluralRule::Slavic,
    },
    LanguageMeta {
        code: "uk",
        plural: PluralRule::Slavic,
    },
    LanguageMeta {
        code: "pl",
        plural: PluralRule::Polish,
    },
    LanguageMeta {
        code: "be",
        plural: PluralRule::Slavic,
    },
];

impl Language {
    /// Every supported language, in display order.
    pub const ALL: [Language; 5] = [
        Language::English,
        Language::Russian,
        Language::Ukrainian,
        Language::Polish,
        Language::Belarusian,
    ];

    /// Position of this language in the per-language tables.
    pub const fn index(self) -> usize {
        match self {
            Language::English => 0,
            Language::Russian => 1,
            Language::Ukrainian => 2,
            Language::Polish => 3,
            Language::Belarusian => 4,
        }
    }

    const fn meta(self) -> LanguageMeta {
        LANGUAGE_META[self.index()]
    }

    /// Short code used for file names and config values.
    pub fn code(&self) -> &'static str {
        self.meta().code
    }

    /// Parse a language tag such as `ru`, `RU`, `ru_RU.UTF-8` or `be-BY`.
    pub fn from_code(code: &str) -> Option<Self> {
        let primary = code.split(['_', '-', '.']).next()?.to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|language| language.code() == primary)
    }

    /// Comma-separated language codes for help/messages.
    pub fn supported_codes_csv() -> String {
        Self::ALL
            .iter()
            .map(|language| language.code())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Resolve the language from the environment with gettext precedence:
    /// `HERDR_LANG`, then `LC_ALL`, `LC_MESSAGES`, `LANG`.
    pub fn from_env_optional() -> Option<Self> {
        ["HERDR_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|variable| std::env::var(variable).ok())
            .find_map(|value| Self::from_code(&value))
    }
}

// Active language, initialised from the environment at startup.
thread_local! {
    static CURRENT_LANGUAGE: Cell<Language> = const { Cell::new(Language::English) };
}
/// Set the active language explicitly.
pub fn set_language(language: Language) {
    CURRENT_LANGUAGE.with(|cell| cell.set(language));
}

/// Return the active language.
pub fn current_language() -> Language {
    CURRENT_LANGUAGE.with(|cell| cell.get())
}

/// Set the active language, preferring the environment over the persisted
/// config (called early in `main` and again after `Config::load`).
pub fn apply_language(configured: Language) {
    set_language(Language::from_env_optional().unwrap_or(configured));
}
// === Linguists ===
//
// One linguist per language, built lazily: the embedded table plus optional
// file overrides from `i18n/<language>.toml` next to `config.toml`.

// One linguist per language, built on first use; afterwards lookup is a plain
// atomic load with no lock. The order must match [`Language::ALL`].
static LINGUISTS: [LazyLock<Linguist>; 5] = [
    LazyLock::new(|| LanguageFactory::create(Language::English)),
    LazyLock::new(|| LanguageFactory::create(Language::Russian)),
    LazyLock::new(|| LanguageFactory::create(Language::Ukrainian)),
    LazyLock::new(|| LanguageFactory::create(Language::Polish)),
    LazyLock::new(|| LanguageFactory::create(Language::Belarusian)),
];

fn linguist(language: Language) -> &'static Linguist {
    &LINGUISTS[language.index()]
}

/// Translate a key in the active language.
///
/// Precedence: file overrides, embedded table for the language, English, then
/// the key itself (see [`MergedSource`]).
pub fn translate(key: &'static str) -> &'static str {
    linguist(current_language()).get(key)
}

/// CLDR cardinal plural category of `count` (one, few, many, other).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluralCategory {
    One,
    Few,
    Many,
    Other,
}

impl Language {
    /// Plural category this language uses for `count`.
    pub fn plural_category(self, count: u64) -> PluralCategory {
        self.meta().plural.category(count)
    }
}

/// Plural variants of one key for one language.
#[derive(Debug, Default)]
pub struct PluralForms {
    pub one: Option<String>,
    pub few: Option<String>,
    pub many: Option<String>,
    pub other: Option<String>,
}

impl PluralForms {
    fn pick(&self, category: PluralCategory) -> Option<&str> {
        let exact = match category {
            PluralCategory::One => self.one.as_deref(),
            PluralCategory::Few => self.few.as_deref(),
            PluralCategory::Many => self.many.as_deref(),
            PluralCategory::Other => self.other.as_deref(),
        };
        exact
            .or(self.other.as_deref())
            .or(self.many.as_deref())
            .or(self.few.as_deref())
            .or(self.one.as_deref())
    }
}

/// Translate a count-dependent key and fill `{count}`.
///
/// Plural forms are inline tables in the dictionary:
/// `ru = { one = "…", few = "…", many = "…" }`. A language without its own
/// forms falls back to English; a key without any forms falls back to the key.
pub fn translate_plural(key: &'static str, count: u64) -> String {
    let language = current_language();
    let text = plural_forms(language, key)
        .and_then(|forms| forms.pick(language.plural_category(count)))
        .unwrap_or(key);
    text.replace("{count}", &count.to_string())
}

fn plural_forms(language: Language, key: &'static str) -> Option<&'static PluralForms> {
    DICTIONARY
        .plurals
        .get(&language)
        .and_then(|table| table.get(key))
        .or_else(|| {
            DICTIONARY
                .plurals
                .get(&Language::English)
                .and_then(|table| table.get(key))
        })
}

// === OOP Design Patterns ===

/// Strategy trait: any source of translations.
pub trait TranslationSource: Send + Sync {
    fn get(&self, key: &str) -> Option<&str>;
}

impl Language {
    /// Embedded translation table for this language.
    fn embedded_table(self) -> &'static HashMap<String, String> {
        DICTIONARY
            .texts
            .get(&self)
            .unwrap_or_else(|| panic!("no embedded translations for {self:?}"))
    }
}

/// Embedded source backed by `i18n/translations.toml`.
pub struct EmbeddedSource {
    language: Language,
}

impl TranslationSource for EmbeddedSource {
    fn get(&self, key: &str) -> Option<&str> {
        self.language.embedded_table().get(key).map(String::as_str)
    }
}

/// File-based override source.
pub struct FileSource {
    overrides: HashMap<String, String>,
}

impl TranslationSource for FileSource {
    fn get(&self, key: &str) -> Option<&str> {
        self.overrides.get(key).map(String::as_str)
    }
}

impl FileSource {
    pub fn load(path: &Path) -> Option<Self> {
        let content = std::fs::read_to_string(path).ok()?;
        let parsed: toml::Value = content.parse().ok()?;
        let translations = parsed.get("translations")?.as_table()?;
        let mut overrides = HashMap::new();
        for (key, value) in translations {
            if let Some(text) = value.as_str() {
                overrides.insert(key.clone(), text.to_string());
            }
        }
        Some(Self { overrides })
    }
}

/// Composite: file overrides, then the language table, then English.
pub struct MergedSource {
    embedded: EmbeddedSource,
    english: EmbeddedSource,
    file: Option<FileSource>,
}

impl TranslationSource for MergedSource {
    fn get(&self, key: &str) -> Option<&str> {
        self.file
            .as_ref()
            .and_then(|file_source| file_source.get(key))
            .or_else(|| self.embedded.get(key))
            .or_else(|| self.english.get(key))
    }
}

/// DI-friendly linguist module.
pub struct Linguist {
    source: Box<dyn TranslationSource>,
}

impl Linguist {
    pub fn new(source: Box<dyn TranslationSource>) -> Self {
        Self { source }
    }
    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.source.get(key).unwrap_or(key)
    }
}

/// Builder for constructing a Linguist.
pub struct LinguistBuilder {
    language: Language,
    file_path: Option<PathBuf>,
}

impl LinguistBuilder {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            file_path: None,
        }
    }
    pub fn with_file_override(mut self, path: PathBuf) -> Self {
        self.file_path = Some(path);
        self
    }
    pub fn build(self) -> Linguist {
        let embedded = EmbeddedSource {
            language: self.language,
        };
        let file = self
            .file_path
            .as_ref()
            .and_then(|path| FileSource::load(path));
        let merged = MergedSource {
            embedded,
            english: EmbeddedSource {
                language: Language::English,
            },
            file,
        };
        Linguist::new(Box::new(merged))
    }
}

/// Factory for creating linguists.
pub struct LanguageFactory;

impl LanguageFactory {
    pub fn create(language: Language) -> Linguist {
        let file_path = Self::default_override_path(language);
        LinguistBuilder::new(language)
            .with_file_override(file_path)
            .build()
    }

    pub fn default_override_path(language: Language) -> PathBuf {
        crate::config::config_path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("i18n")
            .join(format!("{}.toml", language.code()))
    }
}

/// The one translation dictionary: every interface string, all languages
/// side by side, embedded from `i18n/translations.toml` at build time.
const TRANSLATIONS_TOML: &str = include_str!("../i18n/translations.toml");

/// Parsed dictionary: plain text and plural forms per language, built once.
/// The static owns every entry, so references into it live for the process.
struct Dictionary {
    texts: HashMap<Language, HashMap<String, String>>,
    plurals: HashMap<Language, HashMap<String, PluralForms>>,
}

static DICTIONARY: LazyLock<Dictionary> = LazyLock::new(|| {
    let document: toml::Value =
        toml::from_str(TRANSLATIONS_TOML).expect("i18n/translations.toml must be valid TOML");
    let entries = document
        .get("translations")
        .and_then(toml::Value::as_table)
        .expect("i18n/translations.toml must have a [translations] table");
    let mut dictionary = Dictionary {
        texts: HashMap::new(),
        plurals: HashMap::new(),
    };
    for (key, languages) in entries {
        let languages = languages
            .as_table()
            .unwrap_or_else(|| panic!("translation {key} must list languages"));
        for (code, value) in languages {
            let language = Language::from_code(code)
                .unwrap_or_else(|| panic!("unknown language {code} for {key}"));
            match value {
                toml::Value::String(text) => {
                    dictionary
                        .texts
                        .entry(language)
                        .or_default()
                        .insert(key.clone(), text.clone());
                }
                toml::Value::Table(forms) => {
                    let plural = plural_forms_from_table(key, code, forms);
                    dictionary
                        .plurals
                        .entry(language)
                        .or_default()
                        .insert(key.clone(), plural);
                }
                other => panic!(
                    "translation {key}.{code} must be a string or a plural table, got {other:?}"
                ),
            }
        }
    }
    dictionary
});

fn plural_forms_from_table(
    key: &str,
    code: &str,
    forms: &toml::map::Map<String, toml::Value>,
) -> PluralForms {
    let mut plural = PluralForms::default();
    for (category, text) in forms {
        let text = text
            .as_str()
            .unwrap_or_else(|| panic!("plural {key}.{code}.{category} must be a string"))
            .to_string();
        match category.as_str() {
            "one" => plural.one = Some(text),
            "few" => plural.few = Some(text),
            "many" => plural.many = Some(text),
            "other" => plural.other = Some(text),
            other => panic!("unknown plural category {other} for {key}.{code}"),
        }
    }
    plural
}

/// Translate `key` into the active language.
///
/// Convenience macro: `translate!("cli.help.title")` expands to `$crate::i18n::translate("cli.help.title")`.
#[macro_export]
macro_rules! translate {
    ($key:expr) => {
        $crate::i18n::translate($key)
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn default_language_is_english() {
        set_language(Language::English);
        assert_eq!(current_language(), Language::English);
    }

    #[test]
    fn from_code_parses_language_tags() {
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(Language::from_code("RU"), Some(Language::Russian));
        assert_eq!(Language::from_code("ru_RU.UTF-8"), Some(Language::Russian));
        assert_eq!(Language::from_code("be-BY"), Some(Language::Belarusian));
        assert_eq!(Language::from_code("C"), None);
        assert_eq!(Language::from_code(""), None);
    }

    #[test]
    fn language_serde_roundtrip_keeps_config_format() {
        for language in Language::ALL {
            let encoded = toml::Value::String(language.code().to_string());
            let decoded: Language = toml::Value::try_into(encoded).unwrap();
            assert_eq!(decoded, language);
        }
    }

    /// Environment variables are process-wide, so every environment case
    /// lives in one test to keep parallel tests from racing.
    #[test]
    fn language_from_env_follows_gettext_precedence() {
        let _guard = crate::config::test_config_env_lock().lock().unwrap();
        let names = ["HERDR_LANG", "LC_ALL", "LC_MESSAGES", "LANG"];
        let saved: Vec<_> = names
            .iter()
            .map(|name| (*name, std::env::var(name).ok()))
            .collect();
        for name in names {
            std::env::remove_var(name);
        }

        assert_eq!(Language::from_env_optional(), None);

        std::env::set_var("LANG", "ru_RU.UTF-8");
        assert_eq!(Language::from_env_optional(), Some(Language::Russian));

        std::env::set_var("LC_MESSAGES", "uk_UA.UTF-8");
        assert_eq!(Language::from_env_optional(), Some(Language::Ukrainian));

        std::env::set_var("LC_ALL", "pl_PL.UTF-8");
        assert_eq!(Language::from_env_optional(), Some(Language::Polish));

        std::env::set_var("HERDR_LANG", "BE");
        assert_eq!(Language::from_env_optional(), Some(Language::Belarusian));

        // An unsupported tag is skipped and the next variable decides.
        std::env::set_var("HERDR_LANG", "fr_FR.UTF-8");
        assert_eq!(Language::from_env_optional(), Some(Language::Polish));

        for (name, value) in saved {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }

    #[test]
    fn english_table_is_the_reference() {
        set_language(Language::English);
        assert_eq!(translate("app.name"), "herdr");
        assert_eq!(translate("cli.usage.title"), "Usage:");
    }

    #[test]
    fn russian_returns_russian_table() {
        set_language(Language::Russian);
        assert_eq!(translate("app.name"), "herdr");
        assert_eq!(translate("cli.usage.title"), "Использование:");
        assert_eq!(
            translate("app.tagline"),
            "менеджер рабочих областей терминала для ИИ-агентов"
        );
    }

    #[test]
    fn missing_ukrainian_key_falls_back_to_english() {
        set_language(Language::Ukrainian);
        // Ukrainian is partially translated; untouched keys come from English.
        assert_eq!(translate("cli.usage.herdr"), "       herdr [options]");
    }

    #[test]
    fn unknown_key_returns_itself() {
        set_language(Language::English);
        assert_eq!(translate("does.not.exist"), "does.not.exist");
        set_language(Language::Russian);
        assert_eq!(translate("does.not.exist"), "does.not.exist");
    }

    #[test]
    fn translate_macro_expands_to_translate() {
        set_language(Language::Russian);
        assert_eq!(translate!("app.name"), "herdr");
    }

    /// Every key a language can answer, plain text and plural forms alike.
    fn key_set(language: Language) -> BTreeSet<&'static str> {
        let mut keys: BTreeSet<&'static str> = language
            .embedded_table()
            .keys()
            .map(String::as_str)
            .collect();
        if let Some(table) = DICTIONARY.plurals.get(&language) {
            keys.extend(table.keys().map(String::as_str));
        }
        keys
    }

    #[test]
    fn russian_table_covers_all_english_keys() {
        let english = key_set(Language::English);
        let russian = key_set(Language::Russian);
        let missing: Vec<_> = english.difference(&russian).collect();
        assert!(missing.is_empty(), "missing ru translations: {missing:?}");
    }

    /// Ratchet: coverage only grows, and no table invents keys English lacks.
    /// Raise a number when translations are added. New languages default to
    /// floor 0 (add a floor here once seeded).
    #[test]
    fn language_coverage_does_not_regress() {
        let english = key_set(Language::English);
        let minimum: &[(Language, usize)] = &[
            (Language::English, english.len()),
            (Language::Russian, english.len()),
            (Language::Ukrainian, 3),
            (Language::Polish, 3),
            (Language::Belarusian, 3),
        ];
        for language in Language::ALL {
            let keys = key_set(language);
            let floor = minimum
                .iter()
                .find(|(entry, _)| *entry == language)
                .map(|(_, floor)| *floor)
                .unwrap_or(0);
            assert!(
                keys.len() >= floor,
                "{language:?} lost translations: {} < {floor}",
                keys.len()
            );
            let unknown: Vec<_> = keys.difference(&english).collect();
            assert!(
                unknown.is_empty(),
                "{language:?} has keys missing from English: {unknown:?}"
            );
        }
    }

    #[test]
    fn language_metadata_is_consistent() {
        let mut seen_codes = BTreeSet::new();
        for (position, language) in Language::ALL.iter().copied().enumerate() {
            assert_eq!(language.index(), position, "{language:?} index mismatch");
            let code = language.code();
            assert!(seen_codes.insert(code), "duplicate language code: {code}");
            assert_eq!(Language::from_code(code), Some(language));
            assert_eq!(
                Language::from_code(&code.to_ascii_uppercase()),
                Some(language)
            );
            // Plural rule must be reachable for representative counts.
            let _ = language.plural_category(0);
            let _ = language.plural_category(1);
            let _ = language.plural_category(2);
            let _ = language.plural_category(5);
        }
        assert_eq!(LANGUAGE_META.len(), Language::ALL.len());
        assert_eq!(LINGUISTS.len(), Language::ALL.len());
        assert_eq!(
            Language::supported_codes_csv(),
            Language::ALL
                .iter()
                .map(|language| language.code())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    #[test]
    fn language_index_matches_display_order() {
        for (position, language) in Language::ALL.into_iter().enumerate() {
            assert_eq!(language.index(), position);
        }
    }

    #[test]
    fn plural_forms_follow_language_rules() {
        set_language(Language::English);
        assert_eq!(translate_plural("msg.terminals", 1), "1 terminal");
        assert_eq!(translate_plural("msg.terminals", 2), "2 terminals");

        set_language(Language::Russian);
        assert_eq!(translate_plural("msg.terminals", 1), "1 терминал");
        assert_eq!(translate_plural("msg.terminals", 2), "2 терминала");
        assert_eq!(translate_plural("msg.terminals", 5), "5 терминалов");
        assert_eq!(translate_plural("msg.terminals", 11), "11 терминалов");
        assert_eq!(translate_plural("msg.terminals", 21), "21 терминал");
        assert_eq!(translate_plural("msg.terminals", 22), "22 терминала");
    }

    #[test]
    fn plural_without_forms_returns_key() {
        set_language(Language::Russian);
        assert_eq!(translate_plural("does.not.exist", 3), "does.not.exist");
    }

    #[test]
    fn plural_forms_keep_count_placeholder() {
        for language in Language::ALL {
            let Some(table) = DICTIONARY.plurals.get(&language) else {
                continue;
            };
            for (key, forms) in table {
                for text in [
                    forms.one.as_deref(),
                    forms.few.as_deref(),
                    forms.many.as_deref(),
                    forms.other.as_deref(),
                ]
                .into_iter()
                .flatten()
                {
                    assert!(
                        text.contains("{count}"),
                        "{language:?} plural {key} lost {{count}}: {text}"
                    );
                }
            }
        }
    }

    fn placeholders(text: &str) -> Vec<&str> {
        let mut found: Vec<_> = text
            .match_indices('{')
            .map(|(start, _)| {
                let rest = &text[start + 1..];
                &rest[..rest.find('}').unwrap_or(rest.len())]
            })
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn translations_keep_english_placeholders() {
        for language in Language::ALL {
            for (key, english) in Language::English.embedded_table().iter() {
                if let Some(translated) = language.embedded_table().get(key) {
                    assert_eq!(
                        placeholders(translated),
                        placeholders(english),
                        "{language:?} translation of {key} lost or invented a placeholder"
                    );
                }
            }
        }
    }

    #[test]
    fn file_source_overrides_embedded_table() {
        let directory = std::env::temp_dir().join(format!("herdr-i18n-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("ru.toml");
        std::fs::write(
            &path,
            "[translations]\n\"cli.usage.title\" = \"Использование (файл):\"\n",
        )
        .unwrap();

        let linguist = LinguistBuilder::new(Language::Russian)
            .with_file_override(path.clone())
            .build();
        assert_eq!(linguist.get("cli.usage.title"), "Использование (файл):");
        assert_eq!(linguist.get("app.name"), "herdr");

        std::fs::remove_file(&path).unwrap();
        let _ = std::fs::remove_dir(&directory);
    }

    #[test]
    fn factory_override_path_sits_next_to_config() {
        let _guard = crate::config::test_config_env_lock().lock().unwrap();
        let directory =
            std::env::temp_dir().join(format!("herdr-i18n-path-{}", std::process::id()));
        std::env::set_var(
            crate::config::CONFIG_PATH_ENV_VAR,
            directory.join("config.toml"),
        );
        assert_eq!(
            LanguageFactory::default_override_path(Language::Russian),
            directory.join("i18n").join("ru.toml")
        );
        std::env::remove_var(crate::config::CONFIG_PATH_ENV_VAR);
    }
}
