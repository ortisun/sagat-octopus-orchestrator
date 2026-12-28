//! Typed, non-secret namespace variables (feature 021).

use std::{collections::BTreeMap, fmt};

pub const MAX_VARIABLE_VALUE_BYTES: usize = 64 * 1024;
pub const MAX_VARIABLE_REFERENCES: usize = 128;

uuid_id!(
    /// Stable identity of a namespace variable.
    VariableId
);

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VariableName(String);

impl VariableName {
    /// Validates `^[a-z][a-zA-Z0-9_]{0,62}$`.
    ///
    /// # Errors
    /// Returns [`VariableError::InvalidName`] when the identifier is outside the grammar.
    pub fn parse(value: &str) -> Result<Self, VariableError> {
        let bytes = value.as_bytes();
        if bytes.is_empty()
            || bytes.len() > 63
            || !bytes[0].is_ascii_lowercase()
            || !bytes[1..]
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            Err(VariableError::InvalidName)
        } else {
            Ok(Self(value.to_owned()))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VariableName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariableType {
    String,
    Integer,
    Decimal,
    Boolean,
    Json,
}

impl VariableType {
    /// Parses the closed wire vocabulary.
    ///
    /// # Errors
    /// Returns [`VariableError::UnknownType`] for any unrecognised type.
    pub fn parse(value: &str) -> Result<Self, VariableError> {
        match value {
            "string" => Ok(Self::String),
            "integer" => Ok(Self::Integer),
            "decimal" => Ok(Self::Decimal),
            "boolean" => Ok(Self::Boolean),
            "json" => Ok(Self::Json),
            _ => Err(VariableError::UnknownType),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Decimal => "decimal",
            Self::Boolean => "boolean",
            Self::Json => "json",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariableLevel {
    Public,
    Internal,
}

impl VariableLevel {
    /// Parses only the non-secret levels admitted for variables.
    ///
    /// # Errors
    /// Returns [`VariableError::InvalidLevel`] for `pii`, `secret`, or any unknown level.
    pub fn parse(value: &str) -> Result<Self, VariableError> {
        match value {
            "public" => Ok(Self::Public),
            "internal" => Ok(Self::Internal),
            _ => Err(VariableError::InvalidLevel),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Internal => "internal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariableStatus {
    Active,
    Deleted,
}

impl VariableStatus {
    /// # Errors
    /// Returns [`VariableError::DeletedVariableIsTerminal`] when a tombstone would be revived.
    pub const fn transition_to(self, next: Self) -> Result<(), VariableError> {
        if matches!(self, Self::Deleted) && matches!(next, Self::Active) {
            Err(VariableError::DeletedVariableIsTerminal)
        } else {
            Ok(())
        }
    }
}

/// A JSON value independent of any serialization library. Its encoded length is calculated using
/// JSON escaping so adapters cannot bypass the variable byte ceiling with an optimistic estimate.
#[derive(Clone, PartialEq, Eq)]
pub enum JsonValue {
    Null,
    Boolean(bool),
    Number(String),
    String(String),
    Array(Vec<Self>),
    Object(BTreeMap<String, Self>),
}

impl fmt::Debug for JsonValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[json value]")
    }
}

impl JsonValue {
    fn validate(&self) -> Result<(), VariableError> {
        match self {
            Self::Number(value) if !valid_json_number(value) => Err(VariableError::InvalidValue),
            Self::Array(values) => values.iter().try_for_each(Self::validate),
            Self::Object(values) => {
                if values.keys().any(|key| key.contains('\0')) {
                    return Err(VariableError::InvalidValue);
                }
                values.values().try_for_each(Self::validate)
            }
            Self::Null | Self::Boolean(_) | Self::Number(_) | Self::String(_) => Ok(()),
        }
    }

    fn encoded_len(&self) -> Option<usize> {
        match self {
            Self::Null => Some(4),
            Self::Boolean(true) => Some(4),
            Self::Boolean(false) => Some(5),
            Self::Number(value) => Some(value.len()),
            Self::String(value) => json_string_len(value),
            Self::Array(values) => sequence_len(values.iter().map(Self::encoded_len), 2),
            Self::Object(values) => {
                let entries = values.iter().map(|(key, value)| {
                    json_string_len(key)?
                        .checked_add(1)?
                        .checked_add(value.encoded_len()?)
                });
                sequence_len(entries, 2)
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum VariableValueKind {
    String(String),
    Integer(String),
    Decimal(String),
    Boolean(bool),
    Json(JsonValue),
}

/// A value that has passed the type grammar and the 64 KiB hard bound. Its fields are private so an
/// adapter cannot construct an unchecked integer, decimal, or over-bound string.
#[derive(Clone, PartialEq, Eq)]
pub struct VariableValue(VariableValueKind);

impl fmt::Debug for VariableValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[variable value]")
    }
}

impl VariableValue {
    pub fn string(value: &str) -> Result<Self, VariableError> {
        Self::bounded(VariableValueKind::String(value.to_owned()))
    }

    pub fn integer(value: &str) -> Result<Self, VariableError> {
        if !valid_integer(value) {
            return Err(VariableError::InvalidValue);
        }
        Self::bounded(VariableValueKind::Integer(value.to_owned()))
    }

    pub fn decimal(value: &str) -> Result<Self, VariableError> {
        if !valid_decimal(value) {
            return Err(VariableError::InvalidValue);
        }
        Self::bounded(VariableValueKind::Decimal(value.to_owned()))
    }

    #[must_use]
    pub const fn boolean(value: bool) -> Self {
        Self(VariableValueKind::Boolean(value))
    }

    pub fn json(value: JsonValue) -> Result<Self, VariableError> {
        value.validate()?;
        Self::bounded(VariableValueKind::Json(value))
    }

    fn bounded(value: VariableValueKind) -> Result<Self, VariableError> {
        let value = Self(value);
        if value.encoded_len() > MAX_VARIABLE_VALUE_BYTES {
            Err(VariableError::ValueTooLarge)
        } else {
            Ok(value)
        }
    }

    #[must_use]
    pub const fn value_type(&self) -> VariableType {
        match &self.0 {
            VariableValueKind::String(_) => VariableType::String,
            VariableValueKind::Integer(_) => VariableType::Integer,
            VariableValueKind::Decimal(_) => VariableType::Decimal,
            VariableValueKind::Boolean(_) => VariableType::Boolean,
            VariableValueKind::Json(_) => VariableType::Json,
        }
    }

    #[must_use]
    pub fn encoded_len(&self) -> usize {
        match &self.0 {
            VariableValueKind::String(value)
            | VariableValueKind::Integer(value)
            | VariableValueKind::Decimal(value) => value.len(),
            VariableValueKind::Boolean(true) => 4,
            VariableValueKind::Boolean(false) => 5,
            VariableValueKind::Json(value) => value.encoded_len().unwrap_or(usize::MAX),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VariableReference(VariableName);

impl VariableReference {
    /// Parses the only admitted reference shape, `vars.<static-name>`.
    ///
    /// # Errors
    /// Returns [`VariableError::DynamicReference`] for bracket, nested, malformed, or unscoped
    /// references.
    pub fn parse(value: &str) -> Result<Self, VariableError> {
        let Some(name) = value.strip_prefix("vars.") else {
            return Err(VariableError::DynamicReference);
        };
        if name.contains('.') || name.contains('[') || name.contains(']') {
            return Err(VariableError::DynamicReference);
        }
        VariableName::parse(name)
            .map(Self)
            .map_err(|_| VariableError::DynamicReference)
    }

    #[must_use]
    pub const fn name(&self) -> &VariableName {
        &self.0
    }

    /// Enforces the per-definition ceiling after extraction and deduplication.
    ///
    /// # Errors
    /// Returns [`VariableError::ReferenceLimit`] above 128 names.
    pub fn validate_count(names: &[VariableName]) -> Result<(), VariableError> {
        if names.len() > MAX_VARIABLE_REFERENCES {
            Err(VariableError::ReferenceLimit)
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VariableError {
    #[error("variable name must match its identifier grammar")]
    InvalidName,
    #[error("variable type is not supported")]
    UnknownType,
    #[error("variables may be public or internal only")]
    InvalidLevel,
    #[error("variable value does not match its type")]
    InvalidValue,
    #[error("variable value exceeds 65536 bytes")]
    ValueTooLarge,
    #[error("a deleted variable is a terminal tombstone")]
    DeletedVariableIsTerminal,
    #[error("variable references must use a static vars.name")]
    DynamicReference,
    #[error("a definition may reference at most 128 variables")]
    ReferenceLimit,
}

fn valid_integer(value: &str) -> bool {
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    !unsigned.is_empty()
        && unsigned.bytes().all(|byte| byte.is_ascii_digit())
        && (unsigned == "0" || !unsigned.starts_with('0'))
        && value != "-0"
}

fn valid_decimal(value: &str) -> bool {
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let mut parts = unsigned.split('.');
    let integer = parts.next().unwrap_or_default();
    let fraction = parts.next();
    parts.next().is_none()
        && !integer.is_empty()
        && integer.bytes().all(|byte| byte.is_ascii_digit())
        && (integer == "0" || !integer.starts_with('0'))
        && fraction.is_none_or(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
        && value != "-0"
}

fn valid_json_number(value: &str) -> bool {
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let (mantissa, exponent) = unsigned
        .split_once(['e', 'E'])
        .map_or((unsigned, None), |(left, right)| (left, Some(right)));
    let decimal_ok = valid_decimal(mantissa);
    let exponent_ok = exponent.is_none_or(|part| {
        let digits = part.strip_prefix(['+', '-']).unwrap_or(part);
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    });
    decimal_ok && exponent_ok
}

fn json_string_len(value: &str) -> Option<usize> {
    value.chars().try_fold(2_usize, |length, character| {
        let encoded = match character {
            '"' | '\\' | '\u{0008}' | '\u{000C}' | '\n' | '\r' | '\t' => 2,
            '\u{0000}'..='\u{001F}' => 6,
            _ => character.len_utf8(),
        };
        length.checked_add(encoded)
    })
}

fn sequence_len(
    mut lengths: impl Iterator<Item = Option<usize>>,
    delimiters: usize,
) -> Option<usize> {
    let mut count = 0_usize;
    let content = lengths.try_fold(0_usize, |total, length| {
        count += 1;
        total.checked_add(length?)
    })?;
    content
        .checked_add(count.saturating_sub(1))?
        .checked_add(delimiters)
}
