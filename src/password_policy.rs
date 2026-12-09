//! Identity master-password policy evaluation before a personal vault can open.
use crate::password_prelogin::property;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::fmt;

/// Source policy requirements, independent of whether Login enforcement is enabled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    pub min_complexity: u32,
    pub min_length: u32,
    pub require_upper: bool,
    pub require_lower: bool,
    pub require_numbers: bool,
    pub require_special: bool,
    pub enforce_on_login: bool,
}
impl Policy {
    /// Combines applicable source master-password policies from an authenticated Sync.
    ///
    /// # Errors
    /// Rejects malformed policy or organization records rather than dropping requirements.
    pub fn from_sync(sync: &Value) -> Result<Self> {
        let policies = sync.get("policies").filter(|v| !v.is_null());
        let organizations = sync["profile"]
            .get("organizations")
            .filter(|v| !v.is_null());
        let empty = Vec::new();
        let policies = match policies {
            Some(value) => value.as_array().context("Invalid password policy list")?,
            None => &empty,
        };
        let organizations = match organizations {
            Some(value) => value.as_array().context("Invalid organization list")?,
            None => &empty,
        };
        let flag = |value: &Value, name| -> Result<bool> {
            match property(value, name) {
                Value::Null => Ok(false),
                Value::Bool(flag) => Ok(*flag),
                _ => anyhow::bail!("Invalid policy organization flag"),
            }
        };
        let mut eligible = std::collections::HashSet::new();
        for organization in organizations {
            ensure!(organization.is_object(), "Invalid policy organization");
            let status = property(organization, "Status")
                .as_i64()
                .context("Missing organization status")?;
            ensure!((-1..=3).contains(&status), "Invalid organization status");
            ensure!(
                property(organization, "Type")
                    .as_i64()
                    .is_some_and(|role| [0, 1, 2, 4].contains(&role)),
                "Invalid organization role"
            );
            if [1, 2].contains(&status)
                && flag(organization, "Enabled")?
                && flag(organization, "UsePolicies")?
                && !flag(organization, "IsProviderUser")?
            {
                eligible.insert(
                    property(organization, "Id")
                        .as_str()
                        .context("Missing policy organization ID")?,
                );
            }
        }
        let mut result = Self::default();
        for policy in policies {
            ensure!(policy.is_object(), "Invalid password policy record");
            if property(policy, "Type").as_u64() != Some(1) {
                continue;
            }
            if !flag(policy, "Enabled")?
                || !property(policy, "OrganizationId")
                    .as_str()
                    .is_some_and(|id| eligible.contains(id))
            {
                continue;
            }
            let data = property(policy, "Data");
            if data.is_null() {
                continue;
            }
            let other = Self::from_identity(&serde_json::json!({"MasterPasswordPolicy":data}))?;
            result.min_complexity = result.min_complexity.max(other.min_complexity);
            result.min_length = result.min_length.max(other.min_length);
            result.require_upper |= other.require_upper;
            result.require_lower |= other.require_lower;
            result.require_numbers |= other.require_numbers;
            result.require_special |= other.require_special;
            result.enforce_on_login |= other.enforce_on_login;
        }
        Ok(result)
    }
    /// Decodes the source BaseResponse spellings; missing/null fields use neutral defaults.
    ///
    /// # Errors
    /// Rejects malformed policy containers, booleans, or nonnegative integer requirements.
    pub fn from_identity(response: &Value) -> Result<Self> {
        let value = property(response, "MasterPasswordPolicy");
        ensure!(
            value.is_null() || value.is_object(),
            "Invalid master password policy"
        );
        let integer = |name| -> Result<u32> {
            let field = property(value, name);
            if field.is_null() {
                return Ok(0);
            }
            field
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .context("Invalid master password policy requirement")
        };
        let boolean = |name| -> Result<bool> {
            let field = property(value, name);
            if field.is_null() {
                return Ok(false);
            }
            field
                .as_bool()
                .context("Invalid master password policy flag")
        };
        Ok(Self {
            min_complexity: integer("MinComplexity")?,
            min_length: integer("MinLength")?,
            require_upper: boolean("RequireUpper")?,
            require_lower: boolean("RequireLower")?,
            require_numbers: boolean("RequireNumbers")?,
            require_special: boolean("RequireSpecial")?,
            enforce_on_login: boolean("EnforceOnLogin")?,
        })
    }

    /// Applies source UTF-16 length, Unicode case-change and exact ASCII character rules.
    pub fn accepts(&self, score: Option<u8>, password: &str) -> bool {
        if self.min_complexity > 0
            && score.is_some_and(|score| u32::from(score) < self.min_complexity)
        {
            return false;
        }
        if self.min_length as usize > password.encode_utf16().count() {
            return false;
        }
        if self.require_upper && password.to_lowercase() == password {
            return false;
        }
        if self.require_lower && password.to_uppercase() == password {
            return false;
        }
        if self.require_numbers && !password.bytes().any(|byte| byte.is_ascii_digit()) {
            return false;
        }
        if self.require_special && !password.chars().any(|ch| "!@#$%^&*".contains(ch)) {
            return false;
        }
        true
    }

    /// Returns the enforced policy only when the supplied password must change.
    ///
    /// # Errors
    /// Reports malformed identity policy or unavailable bounded strength context.
    pub fn required_change(response: &Value, password: &str, email: &str) -> Result<Option<Self>> {
        let policy = Self::from_identity(response)?;
        if !policy.enforce_on_login {
            return Ok(None);
        }
        let score = crate::registration::password_strength(password, email)?;
        Ok((!policy.accepts(score, password)).then_some(policy))
    }
}

/// A successful authentication grant that must not open a policy-noncompliant vault.
#[derive(Clone, Copy, Debug)]
pub struct PasswordChangeRequired {
    pub policy: Policy,
}
impl fmt::Display for PasswordChangeRequired {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "A master password update is required. Continue in the native password-change flow",
        )
    }
}
impl std::error::Error for PasswordChangeRequired {}
