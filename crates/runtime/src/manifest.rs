//! `plugin.toml` manifest parsing and validation.
//!
//! Only the `[plugin]` table is accepted. Parsing is deliberately dependency
//! free and never loads code.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use wrapper::PluginAbi;

use crate::error::RuntimeError;

/// Declared plugin role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginKind {
    Language,
    Syntax,
    Mixed,
    General,
}

impl PluginKind {
    /// Parses a manifest `kind` value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "language" => Some(Self::Language),
            "syntax" => Some(Self::Syntax),
            "mixed" => Some(Self::Mixed),
            "general" => Some(Self::General),
            _ => None,
        }
    }

    /// Returns the canonical manifest spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::Syntax => "syntax",
            Self::Mixed => "mixed",
            Self::General => "general",
        }
    }
}

/// When the runtime should activate a loaded plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationPolicy {
    /// Activated by [`crate::PluginRuntime::activate_eager`].
    Eager,
    /// Kept inactive until an explicit activation request.
    Lazy,
    /// Kept inactive until an explicit activation request.
    Explicit,
}

impl ActivationPolicy {
    /// Parses a manifest `activation` value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "eager" => Some(Self::Eager),
            "lazy" => Some(Self::Lazy),
            "explicit" => Some(Self::Explicit),
            _ => None,
        }
    }

    /// Returns the canonical manifest spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eager => "eager",
            Self::Lazy => "lazy",
            Self::Explicit => "explicit",
        }
    }
}

/// Validated `plugin.toml` contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginManifest {
    /// Path to the manifest file when parsed from disk.
    pub source_path: Option<PathBuf>,
    /// Stable plugin identifier.
    pub id: String,
    /// Plugin version (semver).
    pub version: String,
    /// Host plugin API version (`major`, `major.minor`, or semver).
    pub api_version: String,
    /// Declared plugin role.
    pub kind: PluginKind,
    /// Dynamic library entry path, already resolved relative to the manifest.
    pub entry: Option<PathBuf>,
    /// Activation policy.
    pub activation: ActivationPolicy,
    /// Plugin identifiers that must activate first.
    pub dependencies: Vec<String>,
    /// Optional plugin-specific extension tags.
    pub extensions: Vec<String>,
}

/// Small semver/API-version checker. Kept in an impl to avoid free functions.
struct VersionCheck;

impl VersionCheck {
    fn is_digits(value: &str) -> bool {
        !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
    }

    fn parse_core(value: &str, min_parts: usize, max_parts: usize) -> Option<(u32, u32, u32)> {
        let without_build = value.split('+').next().unwrap_or(value);
        let core = without_build.split('-').next().unwrap_or(without_build);
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() < min_parts || parts.len() > max_parts {
            return None;
        }
        let mut numbers = [0_u32; 3];
        for (index, part) in parts.iter().enumerate() {
            if !Self::is_digits(part) {
                return None;
            }
            numbers[index] = part.parse::<u32>().ok()?;
        }
        if let Some((_, suffix)) = without_build.split_once('-') {
            let pre = suffix.split('+').next().unwrap_or(suffix);
            if pre.is_empty()
                || !pre
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
            {
                return None;
            }
        }
        if let Some((_, build)) = without_build.split_once('+')
            && (build.is_empty()
                || !build
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-'))
        {
            return None;
        }
        Some((numbers[0], numbers[1], numbers[2]))
    }

    fn valid_semver(value: &str) -> bool {
        Self::parse_core(value, 3, 3).is_some()
    }

    fn api_compatible(value: &str) -> Result<(), String> {
        let Some((major, minor, _patch)) = Self::parse_core(value, 1, 3) else {
            return Err(format!("invalid api_version {value:?}"));
        };
        if major != PluginAbi::MAJOR {
            return Err(format!(
                "api_version major {major} is incompatible with host major {}",
                PluginAbi::MAJOR
            ));
        }
        if minor > PluginAbi::MINOR {
            return Err(format!(
                "api_version minor {minor} is newer than host minor {}",
                PluginAbi::MINOR
            ));
        }
        Ok(())
    }
}

/// Validated plugin identifier helper.
pub(crate) struct PluginIds;

impl PluginIds {
    pub(crate) fn valid(value: &str) -> bool {
        !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    }
}

/// Lexed value in the `[plugin]` table.
#[derive(Clone, Debug)]
enum ManifestValue {
    Text(String),
    Array(Vec<String>),
}

/// Minimal TOML subset parser for `plugin.toml`.
struct ManifestParser<'a> {
    source_path: Option<&'a Path>,
    text: &'a str,
}

impl<'a> ManifestParser<'a> {
    fn new(text: &'a str, source_path: Option<&'a Path>) -> Self {
        Self { source_path, text }
    }

    fn strip_comments(text: &str) -> String {
        let mut output = String::with_capacity(text.len());
        for line in text.lines() {
            let bytes = line.as_bytes();
            let mut index = 0;
            let mut cut = bytes.len();
            let mut basic = false;
            let mut literal = false;
            let mut escaped = false;
            while index < bytes.len() {
                let byte = bytes[index];
                if basic {
                    if escaped {
                        escaped = false;
                    } else if byte == b'\\' {
                        escaped = true;
                    } else if byte == b'"' {
                        basic = false;
                    }
                } else if literal {
                    if byte == b'\'' {
                        literal = false;
                    }
                } else if byte == b'"' {
                    basic = true;
                } else if byte == b'\'' {
                    literal = true;
                } else if byte == b'#' {
                    cut = index;
                    break;
                }
                index += 1;
            }
            output.push_str(&line[..cut]);
            output.push('\n');
        }
        output
    }

    fn find_equals(line: &str) -> Option<usize> {
        let bytes = line.as_bytes();
        let mut index = 0;
        let mut basic = false;
        let mut literal = false;
        let mut escaped = false;
        while index < bytes.len() {
            let byte = bytes[index];
            if basic {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    basic = false;
                }
            } else if literal {
                if byte == b'\'' {
                    literal = false;
                }
            } else if byte == b'"' {
                basic = true;
            } else if byte == b'\'' {
                literal = true;
            } else if byte == b'=' {
                return Some(index);
            }
            index += 1;
        }
        None
    }

    fn bracket_balance(value: &str) -> Result<i32, String> {
        let bytes = value.as_bytes();
        let mut index = 0;
        let mut depth = 0_i32;
        let mut basic = false;
        let mut literal = false;
        let mut escaped = false;
        while index < bytes.len() {
            let byte = bytes[index];
            if basic {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    basic = false;
                }
            } else if literal {
                if byte == b'\'' {
                    literal = false;
                }
            } else if byte == b'"' {
                basic = true;
            } else if byte == b'\'' {
                literal = true;
            } else if byte == b'[' {
                depth += 1;
            } else if byte == b']' {
                depth -= 1;
                if depth < 0 {
                    return Err("unmatched ']' in array".to_owned());
                }
            }
            index += 1;
        }
        Ok(depth)
    }

    fn parse_quoted(text: &str, start: usize) -> Result<(String, usize), String> {
        let rest = text
            .get(start..)
            .ok_or_else(|| "string starts outside value".to_owned())?;
        let mut chars = rest.char_indices();
        let (_, quote) = chars
            .next()
            .ok_or_else(|| "expected quoted string".to_owned())?;
        if quote != '"' && quote != '\'' {
            return Err("expected quoted string".to_owned());
        }
        let mut output = String::new();
        if quote == '\'' {
            for (offset, ch) in chars {
                if ch == '\'' {
                    return Ok((output, start + offset + 1));
                }
                output.push(ch);
            }
            return Err("unterminated literal string".to_owned());
        }
        let mut escaped = false;
        let mut chars = rest.char_indices();
        let _quote = chars.next();
        for (offset, ch) in chars {
            if escaped {
                match ch {
                    'n' => output.push('\n'),
                    'r' => output.push('\r'),
                    't' => output.push('\t'),
                    '"' => output.push('"'),
                    '\\' => output.push('\\'),
                    other => {
                        return Err(format!("unsupported escape sequence \\{other}"));
                    }
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return Ok((output, start + offset + 1));
            } else {
                output.push(ch);
            }
        }
        Err("unterminated basic string".to_owned())
    }

    fn parse_array(text: &str) -> Result<Vec<String>, String> {
        let trimmed = text.trim();
        if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
            return Err("malformed array".to_owned());
        }
        let inner = &trimmed[1..trimmed.len() - 1];
        let bytes = inner.as_bytes();
        let mut position = 0;
        let mut values = Vec::new();
        loop {
            while position < bytes.len() && bytes[position].is_ascii_whitespace() {
                position += 1;
            }
            if position >= bytes.len() {
                break;
            }
            let (value, next) = Self::parse_quoted(inner, position)?;
            values.push(value);
            position = next;
            while position < bytes.len() && bytes[position].is_ascii_whitespace() {
                position += 1;
            }
            if position >= bytes.len() {
                break;
            }
            if bytes[position] == b',' {
                position += 1;
                continue;
            }
            return Err("expected ',' between array elements".to_owned());
        }
        Ok(values)
    }

    fn parse_value(text: &str) -> Result<ManifestValue, String> {
        let trimmed = text.trim();
        if trimmed.starts_with('[') {
            return Self::parse_array(trimmed).map(ManifestValue::Array);
        }
        if trimmed.starts_with('"') || trimmed.starts_with('\'') {
            let (value, end) = Self::parse_quoted(trimmed, 0)?;
            if !trimmed[end..].trim().is_empty() {
                return Err("trailing characters after string value".to_owned());
            }
            return Ok(ManifestValue::Text(value));
        }
        Err("expected string or array of strings".to_owned())
    }

    fn parse(&self) -> Result<HashMap<String, ManifestValue>, String> {
        let stripped = Self::strip_comments(self.text);
        let lines: Vec<&str> = stripped.lines().collect();
        let mut values = HashMap::new();
        let mut in_plugin = false;
        let mut index = 0;
        while index < lines.len() {
            let line = lines[index].trim();
            index += 1;
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') {
                if !line.ends_with(']') {
                    return Err(format!("malformed table header {line:?}"));
                }
                let table = line[1..line.len() - 1].trim();
                if table != "plugin" {
                    return Err(format!("unsupported table [{table}]"));
                }
                if in_plugin {
                    return Err("duplicate [plugin] table".to_owned());
                }
                in_plugin = true;
                continue;
            }
            if !in_plugin {
                return Err("key-value pair outside [plugin] table".to_owned());
            }
            let Some(equals) = Self::find_equals(line) else {
                return Err(format!("expected key = value, found {line:?}"));
            };
            let key = line[..equals].trim();
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
            {
                return Err(format!("invalid key {key:?}"));
            }
            let mut value_text = line[equals + 1..].trim().to_owned();
            while value_text.starts_with('[') && Self::bracket_balance(&value_text)? > 0 {
                if index >= lines.len() {
                    return Err(format!("unterminated array for key {key}"));
                }
                value_text.push('\n');
                value_text.push_str(lines[index].trim());
                index += 1;
            }
            let parsed = Self::parse_value(&value_text)
                .map_err(|message| format!("key {key}: {message}"))?;
            if values.insert(key.to_owned(), parsed).is_some() {
                return Err(format!("duplicate key {key}"));
            }
        }
        if !in_plugin {
            return Err("missing [plugin] table".to_owned());
        }
        Ok(values)
    }

    fn build(self, values: HashMap<String, ManifestValue>) -> Result<PluginManifest, String> {
        let allowed = [
            "id",
            "version",
            "api_version",
            "kind",
            "entry",
            "activation",
            "dependencies",
            "extensions",
        ];
        for key in values.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(format!("unknown key {key}"));
            }
        }
        let take_text = |key: &str| -> Result<String, String> {
            match values.get(key) {
                Some(ManifestValue::Text(value)) => Ok(value.clone()),
                Some(ManifestValue::Array(_)) => Err(format!("key {key} must be a string")),
                None => Err(format!("missing required key {key}")),
            }
        };
        let optional_text = |key: &str| -> Result<Option<String>, String> {
            match values.get(key) {
                Some(ManifestValue::Text(value)) => Ok(Some(value.clone())),
                Some(ManifestValue::Array(_)) => Err(format!("key {key} must be a string")),
                None => Ok(None),
            }
        };
        let optional_array = |key: &str| -> Result<Vec<String>, String> {
            match values.get(key) {
                Some(ManifestValue::Array(values)) => Ok(values.clone()),
                Some(ManifestValue::Text(_)) => Err(format!("key {key} must be an array")),
                None => Ok(Vec::new()),
            }
        };
        let id = take_text("id")?;
        if !PluginIds::valid(&id) {
            return Err(format!("invalid plugin id {id:?}"));
        }
        let version = take_text("version")?;
        if !VersionCheck::valid_semver(&version) {
            return Err(format!("invalid plugin version {version:?}"));
        }
        let api_version = take_text("api_version")?;
        if VersionCheck::parse_core(&api_version, 1, 3).is_none() {
            return Err(format!("invalid api_version {api_version:?}"));
        }
        let kind_text = take_text("kind")?;
        let kind = PluginKind::parse(&kind_text)
            .ok_or_else(|| format!("invalid plugin kind {kind_text:?}"))?;
        let entry_text = take_text("entry")?;
        if entry_text.is_empty() {
            return Err("entry must not be empty".to_owned());
        }
        let base = self
            .source_path
            .and_then(Path::parent)
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let raw_entry = PathBuf::from(&entry_text);
        let entry = if raw_entry.is_absolute() {
            raw_entry
        } else {
            base.join(raw_entry)
        };
        let activation_text = optional_text("activation")?.unwrap_or_else(|| "explicit".to_owned());
        let activation = ActivationPolicy::parse(&activation_text)
            .ok_or_else(|| format!("invalid activation policy {activation_text:?}"))?;
        let dependencies = optional_array("dependencies")?;
        for dependency in &dependencies {
            if !PluginIds::valid(dependency) {
                return Err(format!("invalid dependency id {dependency:?}"));
            }
        }
        let mut seen = std::collections::HashSet::new();
        for dependency in &dependencies {
            if !seen.insert(dependency.as_str()) {
                return Err(format!("duplicate dependency {dependency:?}"));
            }
        }
        let extensions = optional_array("extensions")?;
        for extension in &extensions {
            if extension.is_empty() || extension.starts_with('.') {
                return Err(format!("invalid extension {extension:?}"));
            }
        }
        Ok(PluginManifest {
            source_path: self.source_path.map(Path::to_path_buf),
            id,
            version,
            api_version,
            kind,
            entry: Some(entry),
            activation,
            dependencies,
            extensions,
        })
    }
}

impl PluginManifest {
    /// Parses manifest text without touching the filesystem or loading code.
    pub fn parse_str(text: &str, source_path: Option<&Path>) -> Result<Self, RuntimeError> {
        let path = source_path.map_or_else(|| PathBuf::from("<memory>"), Path::to_path_buf);
        let parser = ManifestParser::new(text, source_path);
        let parsed = parser
            .parse()
            .and_then(|values| parser.build(values))
            .map_err(|message| RuntimeError::Manifest { path, message })?;
        parsed.validate_api_compatibility()?;
        Ok(parsed)
    }

    /// Reads, parses, and checks API compatibility of a manifest file.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, RuntimeError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|error| RuntimeError::Manifest {
            path: path.to_path_buf(),
            message: format!("read failed: {error}"),
        })?;
        Self::parse_str(&text, Some(path))
    }

    /// Builds a manifest for a statically linked descriptor.
    pub fn for_builtin(
        id: &str,
        version: &str,
        kind: PluginKind,
        activation: ActivationPolicy,
        dependencies: Vec<String>,
        extensions: Vec<String>,
    ) -> Result<Self, RuntimeError> {
        let path = PathBuf::from("<builtin>");
        if !PluginIds::valid(id) {
            return Err(RuntimeError::Manifest {
                path,
                message: format!("invalid plugin id {id:?}"),
            });
        }
        if !VersionCheck::valid_semver(version) {
            return Err(RuntimeError::Manifest {
                path,
                message: format!("invalid plugin version {version:?}"),
            });
        }
        for dependency in &dependencies {
            if !PluginIds::valid(dependency) {
                return Err(RuntimeError::Manifest {
                    path,
                    message: format!("invalid dependency id {dependency:?}"),
                });
            }
        }
        for extension in &extensions {
            if extension.is_empty() || extension.starts_with('.') {
                return Err(RuntimeError::Manifest {
                    path,
                    message: format!("invalid extension {extension:?}"),
                });
            }
        }
        Ok(Self {
            source_path: None,
            id: id.to_owned(),
            version: version.to_owned(),
            api_version: format!("{}.{}", PluginAbi::MAJOR, PluginAbi::MINOR),
            kind,
            entry: None,
            activation,
            dependencies,
            extensions,
        })
    }

    /// Checks that the requested plugin API version is compatible with this host.
    pub fn validate_api_compatibility(&self) -> Result<(), RuntimeError> {
        VersionCheck::api_compatible(&self.api_version)
            .map_err(|message| RuntimeError::abi_mismatch("plugin api_version", "1.0", message))
    }

    /// Returns the manifest entry path when present.
    #[must_use]
    pub fn entry(&self) -> Option<&Path> {
        self.entry.as_deref()
    }
}
