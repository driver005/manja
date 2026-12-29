use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::version::VersionCheck;
use super::{ActivationPolicy, ManifestValue, PluginIds, PluginKind, PluginManifest};

/// Minimal TOML subset parser for `plugin.toml`.
pub(super) struct ManifestParser<'a> {
    pub(super) source_path: Option<&'a Path>,
    pub(super) text: &'a str,
}

impl<'a> ManifestParser<'a> {
    pub(super) fn new(text: &'a str, source_path: Option<&'a Path>) -> Self {
        Self { source_path, text }
    }

    /// Releases the borrowed parser; it owns no resources.
    #[allow(dead_code)]
    pub(super) fn destroy(self) {
        let _ = self;
    }

    pub(super) fn strip_comments(text: &str) -> String {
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

    pub(super) fn find_equals(line: &str) -> Option<usize> {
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

    pub(super) fn bracket_balance(value: &str) -> Result<i32, String> {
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

    pub(super) fn parse_quoted(text: &str, start: usize) -> Result<(String, usize), String> {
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

    pub(super) fn parse_array(text: &str) -> Result<Vec<String>, String> {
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

    pub(super) fn parse_value(text: &str) -> Result<ManifestValue, String> {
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

    pub(super) fn parse(&self) -> Result<HashMap<String, ManifestValue>, String> {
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

    pub(super) fn build(
        self,
        values: HashMap<String, ManifestValue>,
    ) -> Result<PluginManifest, String> {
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
        let kind: PluginKind = kind_text
            .parse()
            .map_err(|_| format!("invalid plugin kind {kind_text:?}"))?;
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
        let activation: ActivationPolicy = activation_text
            .parse()
            .map_err(|_| format!("invalid activation policy {activation_text:?}"))?;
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
        let mut manifest = PluginManifest::new(id, version, api_version, kind);
        manifest.source_path = self.source_path.map(Path::to_path_buf);
        manifest.entry = Some(entry);
        manifest.activation = activation;
        manifest.dependencies = dependencies;
        manifest.extensions = extensions;
        Ok(manifest)
    }
}
