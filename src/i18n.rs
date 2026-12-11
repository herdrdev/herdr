//! i18n infrastructure for Herdr (phase 1: CLI + key strings).
//!
//! Translation tables are embedded `HashMap`s built once at first use via
//! `LazyLock`, and can be overridden per language by TOML files under `i18n/`
//! next to `config.toml`. Languages fall back to English for missing keys, and
//! English falls back to the key itself. The active language is resolved from
//! the environment (`HERDR_LANG`, then `LC_ALL`, `LC_MESSAGES`, `LANG`) or from
//! the persisted config via [`apply_language`].

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::Mutex;

/// Supported languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Deserialize, serde::Serialize)]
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

impl Language {
    /// Every supported language, in display order (used by tests that guard
    /// translation coverage of each language).
    #[cfg(test)]
    pub const ALL: [Language; 5] = [
        Language::English,
        Language::Russian,
        Language::Ukrainian,
        Language::Polish,
        Language::Belarusian,
    ];

    /// Short code used for file names and config values.
    pub fn code(&self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Russian => "ru",
            Language::Ukrainian => "uk",
            Language::Polish => "pl",
            Language::Belarusian => "be",
        }
    }

    /// Parse a language tag such as `ru`, `RU`, `ru_RU.UTF-8` or `be-BY`.
    pub fn from_code(code: &str) -> Option<Self> {
        let primary = code.split(['_', '-', '.']).next()?.to_ascii_lowercase();
        match primary.as_str() {
            "en" => Some(Language::English),
            "ru" => Some(Language::Russian),
            "uk" => Some(Language::Ukrainian),
            "pl" => Some(Language::Polish),
            "be" => Some(Language::Belarusian),
            _ => None,
        }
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

static LINGUISTS: LazyLock<Mutex<HashMap<Language, Linguist>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Translate a key in the active language.
///
/// Precedence: file overrides, embedded table for the language, English, then
/// the key itself (see [`MergedSource`]).
pub fn translate(key: &'static str) -> &'static str {
    let language = current_language();
    let mut linguists = LINGUISTS.lock().unwrap();
    linguists
        .entry(language)
        .or_insert_with(|| LanguageFactory::create(language))
        .get(key)
}

// === OOP Design Patterns ===

/// Strategy trait: any source of translations.
pub trait TranslationSource: Send + Sync {
    fn get(&self, key: &'static str) -> Option<&'static str>;
}

impl Language {
    /// Embedded translation table for this language.
    fn embedded_table(self) -> &'static HashMap<&'static str, &'static str> {
        match self {
            Language::English => &ENGLISH_TRANSLATIONS,
            Language::Russian => &RUSSIAN_TRANSLATIONS,
            Language::Ukrainian => &UKRAINIAN_TRANSLATIONS,
            Language::Polish => &POLISH_TRANSLATIONS,
            Language::Belarusian => &BELARUSIAN_TRANSLATIONS,
        }
    }
}

/// Embedded source (zero-allocation, compile-time tables).
pub struct EmbeddedSource {
    language: Language,
}

impl TranslationSource for EmbeddedSource {
    fn get(&self, key: &'static str) -> Option<&'static str> {
        self.language.embedded_table().get(key).copied()
    }
}

/// File-based override source (leaked strings).
pub struct FileSource {
    overrides: HashMap<&'static str, &'static str>,
}

impl TranslationSource for FileSource {
    fn get(&self, key: &'static str) -> Option<&'static str> {
        self.overrides.get(key).copied()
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
                let key: &'static str = Box::leak(key.clone().into_boxed_str());
                let text: &'static str = Box::leak(text.to_string().into_boxed_str());
                overrides.insert(key, text);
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
    fn get(&self, key: &'static str) -> Option<&'static str> {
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
    pub fn get(&self, key: &'static str) -> &'static str {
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
        let embedded = EmbeddedSource { language: self.language };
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

static ENGLISH_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    // --- app identity ---
    translations.insert("app.name", "herdr");
    translations.insert(
        "app.tagline",
        "terminal workspace manager for AI coding agents",
    );
    // --- CLI help / usage ---
    translations.insert("cli.usage.title", "Usage:");
    translations.insert("cli.usage.herdr", "       herdr [options]");
    translations.insert(
        "cli.usage.session",
        "       herdr --session <name> [options]",
    );
    translations.insert(
        "cli.usage.machine",
        "       herdr --machine <label-or-id> <command>",
    );
    translations.insert(
        "cli.usage.remote",
        "       herdr --remote <ssh-target> [--session <name>]",
    );
    translations.insert(
        "cli.usage.session_attach",
        "       herdr session attach <name>",
    );
    translations.insert("cli.usage.completion_zsh", "       herdr completion zsh");
    translations.insert("cli.usage.update", "       herdr update [--handoff]");
    translations.insert(
        "cli.usage.channel",
        "       herdr channel set <stable|preview>",
    );
    translations.insert(
        "cli.usage.machine_cmd",
        "       herdr machine <subcommand> ...",
    );
    translations.insert("cli.usage.server_stop", "       herdr server stop");
    translations.insert(
        "cli.usage.server_reload",
        "       herdr server reload-config",
    );
    translations.insert("cli.usage.api", "       herdr api <subcommand> ...");
    translations.insert("cli.usage.completion", "       herdr completion <shell>");
    translations.insert("cli.usage.config", "       herdr config <subcommand> ...");
    translations.insert(
        "cli.usage.channel_sub",
        "       herdr channel <subcommand> ...",
    );
    translations.insert(
        "cli.usage.workspace",
        "       herdr workspace <subcommand> ...",
    );
    translations.insert(
        "cli.usage.worktree",
        "       herdr worktree <subcommand> ...",
    );
    translations.insert("cli.usage.tab", "       herdr tab <subcommand> ...");
    translations.insert(
        "cli.usage.notification",
        "       herdr notification <subcommand> ...",
    );
    translations.insert("cli.usage.agent", "       herdr agent <subcommand> ...");
    translations.insert("cli.usage.pane", "       herdr pane <subcommand> ...");
    translations.insert(
        "cli.usage.session_cmd",
        "       herdr session <subcommand> ...",
    );
    translations.insert(
        "cli.usage.integration",
        "       herdr integration <subcommand> ...",
    );
    translations.insert("cli.common.title", "Common commands:");
    translations.insert("cmd.herdr", "Launch or attach to the persistent session");
    translations.insert("cmd.status", "Show local client and running server status");
    translations.insert("cmd.update", "Download and install the latest version");
    translations.insert("cmd.completion_zsh", "Generate shell completions for zsh");
    translations.insert(
        "cmd.server_stop",
        "Stop the running server via the API socket",
    );
    translations.insert(
        "cmd.channel_set",
        "Choose the stable or preview update channel",
    );
    translations.insert(
        "cmd.server_reload",
        "Reload config.toml in the running server",
    );
    translations.insert(
        "cmd.config_reset_keys",
        "Back up config.toml and remove custom keybindings",
    );
    translations.insert("cmd.channel", "Manage the stable or preview update channel");
    translations.insert(
        "cmd.api",
        "Inspect socket API metadata and live runtime state",
    );
    translations.insert("cmd.workspace", "Workspace helpers over the socket API");
    translations.insert("cmd.worktree", "Git worktree helpers over the socket API");
    translations.insert("cmd.tab", "Tab helpers over the socket API");
    translations.insert(
        "cmd.notification",
        "Notification helpers over the socket API",
    );
    translations.insert("cmd.agent", "Agent/terminal helpers over the socket API");
    translations.insert("cmd.pane", "Pane control helpers over the socket API");
    translations.insert("cmd.session", "Manage named persistent sessions");
    translations.insert("cmd.integration", "Manage built-in agent integrations");
    translations.insert("cmd.machine", "Manage saved SSH machines");
    translations.insert("cli.advanced.title", "Advanced commands:");
    translations.insert("cmd.server", "Run as headless server");
    translations.insert("cli.options.title", "Options:");
    translations.insert("opt.session", "Use or create a named persistent session");
    translations.insert("opt.machine", "Run an API command on a saved SSH machine");
    translations.insert("opt.remote", "Attach through SSH to a remote Herdr server");
    translations.insert(
        "opt.remote_keybindings",
        "Keybindings for --remote app attach (default: local)",
    );
    translations.insert(
        "opt.handoff",
        "Opt into live handoff for update or remote attach",
    );
    translations.insert("opt.default_config", "Print default configuration and exit");
    translations.insert("opt.skill", "Print the agent skill file and exit");
    translations.insert("opt.version", "Print version and exit");
    translations.insert("opt.help", "Show this help");
    translations.insert("cli.config_path", "Config:");
    translations.insert("cli.logs", "Logs:");
    translations.insert("cli.env", "Env:");
    translations.insert("cli.home", "Home:");
    translations.insert("cli.skill", "Skill:");
    translations.insert(
        "cli.skill_desc",
        "herdr --skill prints agent instructions for driving herdr from a pane",
    );
    translations.insert(
        "env.herdr_config_path",
        "HERDR_CONFIG_PATH overrides config file path",
    );
    translations.insert("home.url", "https://herdr.dev");
    // --- status / error messages ---
    translations.insert("msg.error_prefix", "error:");
    translations.insert("msg.run_help", "run 'herdr --help' for usage");
    translations.insert("msg.arg_not_utf8", "argument {index} is not valid UTF-8");
    translations.insert("msg.unknown_option", "unknown option: {arg}");
    translations.insert("msg.unknown_command", "unknown command: {arg}");
    translations.insert(
        "msg.nested_disabled",
        "nested herdr is disabled by default.",
    );
    translations.insert(
        "msg.nested_see_config",
        "see configuration if you want to enable it.",
    );
    translations.insert("msg.already_running", "herdr is already running");
    translations.insert("msg.socket", "socket:");
    translations.insert(
        "msg.unknown_language",
        "unknown language: {language} (use en, ru, uk, pl or be)",
    );
    translations.insert(
        "msg.config_invalid_toml",
        "config file at {path} is invalid TOML: {err}. Fix it before changing the {context}.",
    );
    translations.insert(
        "msg.config_update_invalid_toml",
        "changing the {context} would make {path} invalid TOML: {err}; leaving config unchanged",
    );
    translations.insert(
        "msg.channel_set_install_action",
        "Run `herdr update` to retry.",
    );
    translations.insert("msg.update_failed", "update failed: {err}");
    translations.insert(
        "msg.channel_set_rejection_windows",
        "stable channel is not available on Windows yet; Windows builds are preview-only",
    );
    translations.insert("msg.config_set_desc", "set interface language");
    translations.insert("msg.channel_context", "update channel");
    translations.insert("msg.language_context", "language");
    translations.insert("msg.version", "herdr {version}");
    // --- config ---
    translations.insert("msg.config_ok", "config: ok");
    translations.insert("msg.config_issues", "config: issues found");
    translations.insert("msg.config_check_usage", "usage: herdr config check");
    translations.insert(
        "msg.config_set_language",
        "Herdr language set to {language} in {path}.",
    );
    translations.insert(
        "msg.config_set_language_usage",
        "usage: herdr config set language <en|ru|uk|pl|be>",
    );
    translations.insert(
        "msg.channel_set",
        "Herdr update channel set to {channel} in {path}.",
    );
    translations.insert("msg.channel_show_usage", "usage: herdr channel show");
    translations.insert(
        "msg.channel_set_usage",
        "usage: herdr channel set <stable|preview>",
    );
    translations.insert("msg.channel_help", "herdr channel commands:");
    translations.insert(
        "msg.channel_show_desc",
        "print the configured update channel",
    );
    translations.insert("msg.channel_set_desc", "choose the update channel");
    translations.insert("msg.config_help", "herdr config commands:");
    translations.insert(
        "msg.config_check_desc",
        "validate config.toml and print diagnostics",
    );
    translations.insert(
        "msg.config_reset_keys_desc",
        "back up config.toml and remove custom keybindings",
    );
    translations
});

static RUSSIAN_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    // --- app identity ---
    translations.insert("app.name", "herdr");
    translations.insert(
        "app.tagline",
        "менеджер рабочих областей терминала для ИИ-агентов",
    );
    // --- CLI help / usage ---
    translations.insert("cli.usage.title", "Использование:");
    translations.insert("cli.usage.herdr", "       herdr [опции]");
    translations.insert("cli.usage.session", "       herdr --session <имя> [опции]");
    translations.insert(
        "cli.usage.machine",
        "       herdr --machine <метка-или-id> <команда>",
    );
    translations.insert(
        "cli.usage.remote",
        "       herdr --remote <цель-ssh> [--session <имя>]",
    );
    translations.insert(
        "cli.usage.session_attach",
        "       herdr session attach <имя>",
    );
    translations.insert("cli.usage.completion_zsh", "       herdr completion zsh");
    translations.insert("cli.usage.update", "       herdr update [--handoff]");
    translations.insert(
        "cli.usage.channel",
        "       herdr channel set <стабильный|предварительный>",
    );
    translations.insert(
        "cli.usage.machine_cmd",
        "       herdr machine <подкоманда> ...",
    );
    translations.insert("cli.usage.server_stop", "       herdr server stop");
    translations.insert(
        "cli.usage.server_reload",
        "       herdr server reload-config",
    );
    translations.insert("cli.usage.api", "       herdr api <подкоманда> ...");
    translations.insert("cli.usage.completion", "       herdr completion <оболочка>");
    translations.insert("cli.usage.config", "       herdr config <подкоманда> ...");
    translations.insert(
        "cli.usage.channel_sub",
        "       herdr channel <подкоманда> ...",
    );
    translations.insert(
        "cli.usage.workspace",
        "       herdr workspace <подкоманда> ...",
    );
    translations.insert(
        "cli.usage.worktree",
        "       herdr worktree <подкоманда> ...",
    );
    translations.insert("cli.usage.tab", "       herdr tab <подкоманда> ...");
    translations.insert(
        "cli.usage.notification",
        "       herdr notification <подкоманда> ...",
    );
    translations.insert("cli.usage.agent", "       herdr agent <подкоманда> ...");
    translations.insert("cli.usage.pane", "       herdr pane <подкоманда> ...");
    translations.insert(
        "cli.usage.session_cmd",
        "       herdr session <подкоманда> ...",
    );
    translations.insert(
        "cli.usage.integration",
        "       herdr integration <подкоманда> ...",
    );
    translations.insert("cli.common.title", "Общие команды:");
    translations.insert(
        "cmd.herdr",
        "Запустить или прикрепиться к постоянной сессии",
    );
    translations.insert(
        "cmd.status",
        "Показать локальный клиент и запущенный сервер",
    );
    translations.insert("cmd.update", "Скачать и установить последнюю версию");
    translations.insert(
        "cmd.completion_zsh",
        "Сгенерировать дополнения оболочки для zsh",
    );
    translations.insert(
        "cmd.server_stop",
        "Остановить запущенный сервер через API-сокет",
    );
    translations.insert(
        "cmd.channel_set",
        "Выбрать канал обновления стабильный или предварительный",
    );
    translations.insert(
        "cmd.server_reload",
        "Перезагрузить config.toml в запущенном сервере",
    );
    translations.insert(
        "cmd.config_reset_keys",
        "Сделать резерт config.toml и удалить пользовательские привязки клавиш",
    );
    translations.insert(
        "cmd.channel",
        "Управлять каналом обновления стабильный или предварительный",
    );
    translations.insert(
        "cmd.api",
        "Изучить метаданные API сокета и текущее состояние среды выполнения",
    );
    translations.insert(
        "cmd.workspace",
        "Вспомогательные команды рабочей области через API сокета",
    );
    translations.insert(
        "cmd.worktree",
        "Команды помощника git worktree через API сокета",
    );
    translations.insert(
        "cmd.tab",
        "Вспомогательные команды вкладок через API сокета",
    );
    translations.insert(
        "cmd.notification",
        "Вспомогательные команды уведомлений через API сокета",
    );
    translations.insert(
        "cmd.agent",
        "Вспомогательные команды агента/терминала через API сокета",
    );
    translations.insert(
        "cmd.pane",
        "Вспомогательные команды управления панелью через API сокета",
    );
    translations.insert("cmd.session", "Управлять именованными постоянными сессиями");
    translations.insert(
        "cmd.integration",
        "Управлять встроенными интеграциями агентов",
    );
    translations.insert("cmd.machine", "Управлять сохранёнными SSH-машинами");
    translations.insert("cli.advanced.title", "Расширенные команды:");
    translations.insert("cmd.server", "Запустить как головной сервер");
    translations.insert("cli.options.title", "Опции:");
    translations.insert(
        "opt.session",
        "Использовать или создать именованную постоянную сессию",
    );
    translations.insert(
        "opt.machine",
        "Выполнить API-команду на сохранённой SSH-машине",
    );
    translations.insert(
        "opt.remote",
        "Присоединиться через SSH к удалённому серверу Herdr",
    );
    translations.insert(
        "opt.remote_keybindings",
        "Привязки клавиш для подключения --remote (по умолчанию: локальные)",
    );
    translations.insert(
        "opt.handoff",
        "Включить живую передачу для обновления или подключения удалённо",
    );
    translations.insert(
        "opt.default_config",
        "Распечатать конфигурацию по умолчанию и выйти",
    );
    translations.insert("opt.skill", "Распечатать файл навыка агента и выйти");
    translations.insert("opt.version", "Распечатать версию и выйти");
    translations.insert("opt.help", "Показать эту справку");
    translations.insert("cli.config_path", "Конфиг:");
    translations.insert("cli.logs", "Логи:");
    translations.insert("cli.env", "Переменные окружения:");
    translations.insert("cli.home", "Домашняя страница:");
    translations.insert("cli.skill", "Навык:");
    translations.insert(
        "cli.skill_desc",
        "herdr --skill печатает инструкции агента для управления herdr из панели",
    );
    translations.insert(
        "env.herdr_config_path",
        "HERDR_CONFIG_PATH переопределяет путь к файлу конфигурации",
    );
    translations.insert("home.url", "https://herdr.dev");
    // --- status / error messages ---
    translations.insert("msg.error_prefix", "ошибка:");
    translations.insert("msg.run_help", "запустите 'herdr --help' для справки");
    translations.insert(
        "msg.arg_not_utf8",
        "аргумент {index} не является допустимым UTF-8",
    );
    translations.insert("msg.unknown_option", "неизвестная опция: {arg}");
    translations.insert("msg.unknown_command", "неизвестная команда: {arg}");
    translations.insert(
        "msg.nested_disabled",
        "вложенный herdr отключен по умолчанию.",
    );
    translations.insert(
        "msg.nested_see_config",
        "см. конфигурацию, если вы хотите включить его.",
    );
    translations.insert("msg.already_running", "herdr уже запущен");
    translations.insert("msg.socket", "сокет:");
    translations.insert("msg.version", "herdr {version}");
    translations.insert(
        "msg.unknown_language",
        "неизвестный язык: {language} (используйте en, ru, uk, pl или be)",
    );
    translations.insert("msg.config_invalid_toml", "файл конфигурации {path} содержит некорректный TOML: {err}. Исправьте его перед изменением {context}.");
    translations.insert("msg.config_update_invalid_toml", "изменение {context} сделает {path} некорректным TOML: {err}; конфигурация оставлена без изменений");
    translations.insert(
        "msg.channel_set_install_action",
        "Запустите `herdr update` для повторной попытки.",
    );
    translations.insert("msg.update_failed", "обновление не удалось: {err}");
    translations.insert(
        "msg.channel_set_rejection_windows",
        "канал stable недоступен в Windows; сборки Windows доступны только в режиме preview",
    );
    translations.insert("msg.config_set_desc", "установить язык интерфейса");
    translations.insert("msg.channel_context", "канал обновления");
    translations.insert("msg.language_context", "язык");
    // --- config ---
    translations.insert("msg.config_ok", "конфиг: в порядке");
    translations.insert("msg.config_issues", "конфиг: обнаружены проблемы");
    translations.insert(
        "msg.config_check_usage",
        "использование: herdr config check",
    );
    translations.insert(
        "msg.config_set_language",
        "Язык herdr установлен на {language} в {path}.",
    );
    translations.insert(
        "msg.config_set_language_usage",
        "использование: herdr config set language <en|ru|uk|pl|be>",
    );
    translations.insert(
        "msg.channel_set",
        "Канал обновления herdr установлен на {channel} в {path}.",
    );
    translations.insert(
        "msg.channel_show_usage",
        "использование: herdr channel show",
    );
    translations.insert(
        "msg.channel_set_usage",
        "использование: herdr channel set <стабильный|предварительный>",
    );
    translations.insert("msg.channel_help", "команды herdr channel:");
    translations.insert(
        "msg.channel_show_desc",
        "напечатать настроенный канал обновления",
    );
    translations.insert("msg.channel_set_desc", "выбрать канал обновления");
    translations.insert("msg.config_help", "команды herdr config:");
    translations.insert(
        "msg.config_check_desc",
        "проверить config.toml и напечатать диагностику",
    );
    translations.insert(
        "msg.config_reset_keys_desc",
        "сделать резервную копию config.toml и удалить пользовательские привязки клавиш",
    );
    translations
});

static UKRAINIAN_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    translations.insert("app.name", "herdr");
    translations.insert("app.tagline", "менеджер робочих областей терміналу для ШІ-агентів");
    translations.insert("cli.usage.title", "Використання:");
    translations
});

static POLISH_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    translations.insert("app.name", "herdr");
    translations.insert("app.tagline", "menedżer przestrzeni roboczych terminala dla agentów AI");
    translations.insert("cli.usage.title", "Użycie:");
    translations
});

static BELARUSIAN_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    translations.insert("app.name", "herdr");
    translations.insert("app.tagline", "менеджар рабочых абласцей тэрмінала для ІІ-агентаў");
    translations.insert("cli.usage.title", "Выкарыстанне:");
    translations
});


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

    #[test]
    fn russian_table_covers_all_english_keys() {
        let missing: Vec<_> = ENGLISH_TRANSLATIONS
            .keys()
            .filter(|key| !RUSSIAN_TRANSLATIONS.contains_key(**key))
            .copied()
            .collect();
        assert!(missing.is_empty(), "missing ru translations: {missing:?}");
    }

    /// Ratchet: coverage only grows, and no table invents keys English lacks.
    /// Raise a number when translations are added.
    #[test]
    fn language_coverage_does_not_regress() {
        let minimum: &[(Language, usize)] = &[
            (Language::English, ENGLISH_TRANSLATIONS.len()),
            (Language::Russian, ENGLISH_TRANSLATIONS.len()),
            (Language::Ukrainian, 3),
            (Language::Polish, 3),
            (Language::Belarusian, 3),
        ];
        for language in Language::ALL {
            let table = language.embedded_table();
            let floor = minimum
                .iter()
                .find(|(entry, _)| *entry == language)
                .unwrap()
                .1;
            assert!(
                table.len() >= floor,
                "{language:?} lost translations: {} < {floor}",
                table.len()
            );
            let unknown: Vec<_> = table
                .keys()
                .filter(|key| !ENGLISH_TRANSLATIONS.contains_key(**key))
                .collect();
            assert!(
                unknown.is_empty(),
                "{language:?} has keys missing from English: {unknown:?}"
            );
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
            for (key, english) in ENGLISH_TRANSLATIONS.iter() {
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
