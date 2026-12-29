//! Generic service call marshalling validation.

use std::collections::{HashMap, HashSet};

use crate::error::GeneratorError;
use crate::types::{CallbackDef, Scalar, ServiceArgDef, ServiceCallDef, ServiceReplyDef};

use super::abi::AbiType;
use super::resolver::Resolver;

impl ServiceCallDef {
    /// Validates call metadata, arguments, host parameter, and reply conversion against a callback.
    pub(crate) fn validate_against(
        &self,
        callback: &CallbackDef,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        let missing = self.missing.as_deref().unwrap_or("error");
        match missing {
            "error" | "ok" => {}
            other => {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` has unknown missing policy `{other}`",
                    self.variant
                )));
            }
        }
        self.reply.validate()?;
        if missing == "ok" && self.reply.kind != "done" {
            return Err(GeneratorError::schema(format!(
                "service call `{}` missing=ok requires a done reply",
                self.variant
            )));
        }
        let mut arg_by_param = HashMap::new();
        let mut arg_fields = HashSet::new();
        for arg in &self.args {
            if arg_by_param.insert(arg.param.as_str(), arg).is_some() {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` maps parameter `{}` twice",
                    self.variant, arg.param
                )));
            }
            if !arg_fields.insert(arg.field.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` has duplicate field `{}`",
                    self.variant, arg.field
                )));
            }
            let Some(param) = callback.params.iter().find(|param| param.name == arg.param) else {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` references missing callback parameter `{}`",
                    self.variant, arg.param
                )));
            };
            if param.context {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` arg `{}` cannot use the context parameter",
                    self.variant, arg.param
                )));
            }
            let ty = AbiType::parse(&param.abi_type)?;
            arg.validate_against(&self.variant, &ty, resolver)?;
        }
        let mut host_param = None;
        if let Some(host_name) = &self.host_param {
            let Some(param) = callback
                .params
                .iter()
                .find(|param| param.name == *host_name)
            else {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` host_param `{host_name}` is not a callback parameter",
                    self.variant
                )));
            };
            if param.context || arg_by_param.contains_key(host_name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` host_param `{host_name}` conflicts with another parameter role",
                    self.variant
                )));
            }
            if AbiType::parse(&param.abi_type)?
                != (AbiType::Pointer {
                    mutable: false,
                    target: Box::new(AbiType::Named("ManjaHostApiV1".to_owned())),
                })
            {
                return Err(GeneratorError::schema(format!(
                    "service call `{}` host_param `{host_name}` must be *const ManjaHostApiV1",
                    self.variant
                )));
            }
            host_param = Some(host_name.as_str());
        }
        let reply_params = self.reply.validate_against(
            &self.variant,
            callback,
            &arg_by_param,
            host_param,
            resolver,
        )?;
        if callback.returns == "void" && self.reply.kind != "done" {
            return Err(GeneratorError::schema(format!(
                "service call `{}` void callback requires a done reply",
                self.variant
            )));
        }
        if callback.returns != "void" && callback.returns != "i32" {
            return Err(GeneratorError::schema(format!(
                "service call `{}` callback must return i32 or void",
                self.variant
            )));
        }
        for param in &callback.params {
            if param.context
                || arg_by_param.contains_key(param.name.as_str())
                || host_param == Some(param.name.as_str())
                || reply_params.contains(param.name.as_str())
            {
                continue;
            }
            return Err(GeneratorError::schema(format!(
                "service call `{}` does not map callback parameter `{}`",
                self.variant, param.name
            )));
        }
        Ok(())
    }
}

impl ServiceArgDef {
    /// Validates one argument conversion kind against its callback parameter type.
    pub(crate) fn validate_against(
        &self,
        call_variant: &str,
        ty: &AbiType,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        match self.kind.as_str() {
            "string" => {
                if !matches!(ty, AbiType::Named(name) if name == "ManjaString") {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` arg `{}` kind string requires ManjaString",
                        self.param
                    )));
                }
            }
            "copy" => {
                if !resolver.is_copy_type(ty)? {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` arg `{}` kind copy requires a copyable type",
                        self.param
                    )));
                }
            }
            "ref" => {
                let ok = matches!(
                    ty,
                    AbiType::Pointer { target, .. }
                        if matches!(target.as_ref(), AbiType::Named(name) if resolver.tables().structs.contains(name.as_str()))
                );
                if !ok {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` arg `{}` kind ref requires a pointer to a struct",
                        self.param
                    )));
                }
            }
            other => {
                return Err(GeneratorError::schema(format!(
                    "service call `{call_variant}` arg `{}` has unknown kind `{other}`",
                    self.param
                )));
            }
        }
        Ok(())
    }
}

impl ServiceReplyDef {
    /// Validates reply conversion shape and returns the callback parameters consumed by it.
    pub(crate) fn validate_against<'r>(
        &'r self,
        call_variant: &str,
        callback: &CallbackDef,
        arg_by_param: &HashMap<&str, &ServiceArgDef>,
        host_param: Option<&str>,
        resolver: &Resolver<'_, '_>,
    ) -> Result<HashSet<&'r str>, GeneratorError> {
        let mut reply_params = HashSet::new();
        match self.kind.as_str() {
            "done" => {
                if self.param.is_some()
                    || self.buffer_param.is_some()
                    || self.capacity_param.is_some()
                    || self.written_param.is_some()
                {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` done reply must not define params"
                    )));
                }
            }
            "out" => {
                if self.buffer_param.is_some()
                    || self.capacity_param.is_some()
                    || self.written_param.is_some()
                {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` out reply may only define param"
                    )));
                }
                let Some(param_name) = self.param.as_deref() else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` out reply requires param"
                    )));
                };
                let Some(param) = callback
                    .params
                    .iter()
                    .find(|param| param.name == param_name)
                else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` out param `{param_name}` is not a callback parameter"
                    )));
                };
                if param.context
                    || arg_by_param.contains_key(param_name)
                    || host_param == Some(param_name)
                {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` out param `{param_name}` conflicts with another parameter role"
                    )));
                }
                let ty = AbiType::parse(&param.abi_type)?;
                let AbiType::Pointer {
                    mutable: true,
                    target,
                } = ty
                else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` out param `{param_name}` must be a mutable pointer"
                    )));
                };
                if !resolver.is_out_target_type(&target)? {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` out param `{param_name}` must point to a scalar or scalar alias or pointer"
                    )));
                }
                reply_params.insert(param_name);
            }
            "buffer" => {
                if self.param.is_some() {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` buffer reply must not define param"
                    )));
                }
                let Some(buffer_name) = self.buffer_param.as_deref() else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` buffer reply requires buffer_param"
                    )));
                };
                let Some(capacity_name) = self.capacity_param.as_deref() else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` buffer reply requires capacity_param"
                    )));
                };
                let Some(written_name) = self.written_param.as_deref() else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` buffer reply requires written_param"
                    )));
                };
                let Some(buffer_param) = callback
                    .params
                    .iter()
                    .find(|param| param.name == buffer_name)
                else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` buffer_param `{buffer_name}` is not a callback parameter"
                    )));
                };
                let Some(written_param) = callback
                    .params
                    .iter()
                    .find(|param| param.name == written_name)
                else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` written_param `{written_name}` is not a callback parameter"
                    )));
                };
                if buffer_param.context
                    || written_param.context
                    || buffer_param.name == written_param.name
                    || arg_by_param.contains_key(buffer_name)
                    || arg_by_param.contains_key(written_name)
                    || host_param == Some(buffer_name)
                    || host_param == Some(written_name)
                {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` buffer params conflict with another parameter role"
                    )));
                }
                if AbiType::parse(&buffer_param.abi_type)?
                    != (AbiType::Pointer {
                        mutable: true,
                        target: Box::new(AbiType::Scalar(Scalar::U8)),
                    })
                {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` buffer_param `{buffer_name}` must be *mut u8"
                    )));
                }
                if AbiType::parse(&written_param.abi_type)?
                    != (AbiType::Pointer {
                        mutable: true,
                        target: Box::new(AbiType::Scalar(Scalar::Usize)),
                    })
                {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` written_param `{written_name}` must be *mut usize"
                    )));
                }
                let Some(capacity_arg) = arg_by_param.get(capacity_name) else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` capacity_param `{capacity_name}` must also be a call arg"
                    )));
                };
                if capacity_arg.kind != "copy" {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` capacity_param `{capacity_name}` must use kind copy"
                    )));
                }
                let capacity_param = callback
                    .params
                    .iter()
                    .find(|param| param.name == capacity_name)
                    .ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "service call `{call_variant}` capacity_param `{capacity_name}` is not a callback parameter"
                        ))
                    })?;
                if !matches!(
                    AbiType::parse(&capacity_param.abi_type)?,
                    AbiType::Scalar(Scalar::Usize)
                ) {
                    return Err(GeneratorError::schema(format!(
                        "service call `{call_variant}` capacity_param `{capacity_name}` must be usize"
                    )));
                }
                reply_params.insert(buffer_name);
                reply_params.insert(written_name);
            }
            other => {
                return Err(GeneratorError::schema(format!(
                    "service call `{call_variant}` has unknown reply kind `{other}`"
                )));
            }
        }
        Ok(reply_params)
    }
}
