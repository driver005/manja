use proc_macro::TokenStream;
use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::{format_ident, quote};
use syn::parse::Parser;
use syn::{
    Expr, FnArg, GenericArgument, ImplItem, ItemImpl, ItemStruct, Lit, LitByteStr, LitStr, Meta,
    PathArguments, ReturnType, Signature, Token, Type, punctuated::Punctuated,
};

const ASPECTS: &[(&str, &str)] = &[
    ("ModelDriver", "ModelOpsV1"),
    ("EmbeddingDriver", "EmbeddingOpsV1"),
    ("ToolDriver", "ToolOpsV1"),
    ("MemoryDriver", "MemoryOpsV1"),
    ("ContextDriver", "ContextOpsV1"),
    ("ChannelDriver", "ChannelOpsV1"),
    ("PolicyDriver", "PolicyOpsV1"),
    ("StrategyDriver", "StrategyOpsV1"),
    ("ObserverDriver", "ObserverOpsV1"),
    ("WorkspaceDriver", "WorkspaceOpsV1"),
    ("ExecutorDriver", "ExecutorOpsV1"),
    ("KnowledgeDriver", "KnowledgeOpsV1"),
    ("SubagentDriver", "SubagentOpsV1"),
    ("SessionDriver", "SessionOpsV1"),
    ("TurnDriver", "TurnOpsV1"),
];

struct Op {
    method: Ident,
    request: Option<Type>,
    response: Type,
    mutable: bool,
}

fn trait_path(item: &ItemImpl) -> Result<syn::Path, syn::Error> {
    let (_, path, _) = item.trait_.as_ref().ok_or_else(|| {
        syn::Error::new_spanned(
            &item.self_ty,
            "#[abi::driver] must be applied to `impl XDriver for T`",
        )
    })?;
    Ok(path.clone())
}

fn self_ident(item: &ItemImpl) -> Ident {
    match item.self_ty.as_ref() {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map(|s| s.ident.clone())
            .unwrap_or_else(|| Ident::new("plugin", Span::call_site())),
        _ => Ident::new("plugin", Span::call_site()),
    }
}

fn inner_ref(ty: &Type) -> Result<Type, syn::Error> {
    match ty {
        Type::Reference(r) => Ok((*r.elem).clone()),
        other => Err(syn::Error::new_spanned(other, "expected `&T` parameter")),
    }
}

fn parse_result(ty: &Type) -> Result<Type, syn::Error> {
    let Type::Path(p) = ty else {
        return Err(syn::Error::new_spanned(
            ty,
            "driver methods must return `Result<T, Status>`",
        ));
    };
    let seg = p
        .path
        .segments
        .last()
        .ok_or_else(|| syn::Error::new_spanned(ty, "empty path"))?;
    if seg.ident != "Result" {
        return Err(syn::Error::new_spanned(
            ty,
            "driver methods must return `Result<T, Status>`",
        ));
    }
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return Err(syn::Error::new_spanned(ty, "expected `Result<T, Status>`"));
    };
    let Some(GenericArgument::Type(response)) = args.args.first() else {
        return Err(syn::Error::new_spanned(ty, "expected `Result<T, Status>`"));
    };
    Ok(response.clone())
}

fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Tuple(t) if t.elems.is_empty())
}

fn parse_op(sig: &Signature) -> Result<Op, syn::Error> {
    let receiver = sig.inputs.first().and_then(|arg| match arg {
        FnArg::Receiver(r) => Some(r),
        _ => None,
    });
    let Some(receiver) = receiver else {
        return Err(syn::Error::new_spanned(
            sig,
            "driver methods need a `self` receiver",
        ));
    };
    let mutable = receiver.mutability.is_some();

    let params: Vec<Type> = sig
        .inputs
        .iter()
        .skip(1)
        .map(|arg| match arg {
            FnArg::Typed(pat) => (*pat.ty).clone(),
            FnArg::Receiver(_) => unreachable!(),
        })
        .collect();

    let request = match params.as_slice() {
        [request, _call] => Some(inner_ref(request)?),
        [_call] => None,
        _ => {
            return Err(syn::Error::new_spanned(
                sig,
                "driver methods take `(&mut self, request: &T, call: &CallInfoV1)` or `(&self, call: &CallInfoV1)`",
            ));
        }
    };

    let response = match &sig.output {
        ReturnType::Type(_, ty) => parse_result(ty)?,
        ReturnType::Default => {
            return Err(syn::Error::new_spanned(
                sig,
                "driver methods must return `Result<T, Status>`",
            ));
        }
    };

    Ok(Op {
        method: sig.ident.clone(),
        request,
        response,
        mutable,
    })
}

fn op_callback(plugin_ty: &Type, trait_path: &syn::Path, op: &Op, cb: &Ident) -> TokenStream2 {
    let method = &op.method;
    let response = &op.response;
    let unit = is_unit(response);

    let receiver = if op.mutable {
        quote!(&mut *plugin.cast::<#plugin_ty>())
    } else {
        quote!(&*plugin.cast::<#plugin_ty>())
    };

    let (params, nulls, call_args) = match (&op.request, unit) {
        (Some(request), false) => (
            quote!(
                plugin: *mut ::std::ffi::c_void,
                request: *const #request,
                out_response: *mut #response,
                call: *const ::abi::CallInfoV1,
                status: *mut ::abi::Status,
            ),
            quote!(
                plugin.is_null() || request.is_null() || out_response.is_null() || call.is_null()
            ),
            quote!(&*request, &*call),
        ),
        (Some(request), true) => (
            quote!(
                plugin: *mut ::std::ffi::c_void,
                request: *const #request,
                call: *const ::abi::CallInfoV1,
                status: *mut ::abi::Status,
            ),
            quote!(plugin.is_null() || request.is_null() || call.is_null()),
            quote!(&*request, &*call),
        ),
        (None, false) => (
            quote!(
                plugin: *mut ::std::ffi::c_void,
                out_response: *mut #response,
                call: *const ::abi::CallInfoV1,
                status: *mut ::abi::Status,
            ),
            quote!(plugin.is_null() || out_response.is_null() || call.is_null()),
            quote!(&*call),
        ),
        (None, true) => (
            quote!(
                plugin: *mut ::std::ffi::c_void,
                call: *const ::abi::CallInfoV1,
                status: *mut ::abi::Status,
            ),
            quote!(plugin.is_null() || call.is_null()),
            quote!(&*call),
        ),
    };

    let ok_arm = if unit {
        quote!(Ok(Ok(())) => unsafe { (*status).code = ::abi::StatusCode::Ok, })
    } else {
        quote!(
            Ok(Ok(value)) => unsafe {
                *out_response = value;
                (*status).code = ::abi::StatusCode::Ok;
            },
        )
    };

    quote! {
        #[allow(non_snake_case)]
        unsafe extern "C" fn #cb(
            #params
        ) {
            if status.is_null() {
                return;
            }
            if #nulls {
                unsafe { (*status).code = ::abi::StatusCode::InvalidArgument; }
                return;
            }
            let result = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| unsafe {
                <#plugin_ty as #trait_path>::#method(#receiver, #call_args)
            }));
            match result {
                #ok_arm
                Ok(Err(error)) => unsafe { *status = error },
                Err(_) => unsafe { (*status).code = ::abi::StatusCode::Panic },
            }
        }
    }
}

fn ops_base(ops: &str) -> &str {
    ops.trim_end_matches("V1")
}

fn aspect_variant(ops: &str) -> &str {
    ops_base(ops).trim_end_matches("Ops")
}

fn provider_trait(ops: &str) -> String {
    format!("{}Provider", ops_base(ops))
}

fn expand_driver(item: &ItemImpl) -> Result<TokenStream2, syn::Error> {
    let path = trait_path(item)?;
    let driver_name = path
        .segments
        .last()
        .map(|s| s.ident.to_string())
        .unwrap_or_default();
    let (_, ops_name) = ASPECTS
        .iter()
        .copied()
        .find(|(driver, _)| *driver == driver_name)
        .ok_or_else(|| {
            syn::Error::new_spanned(
                &path,
                "#[abi::driver] supports ModelDriver, EmbeddingDriver, ToolDriver, MemoryDriver, ContextDriver, ChannelDriver, PolicyDriver, StrategyDriver, ObserverDriver, WorkspaceDriver, ExecutorDriver, KnowledgeDriver, SubagentDriver, SessionDriver, TurnDriver",
            )
        })?;
    let ops_ident = Ident::new(ops_name, Span::call_site());
    let provider_ident = Ident::new(&provider_trait(ops_name), Span::call_site());

    let self_ty: &Type = &item.self_ty;
    let prefix = format_ident!("__abi_{}", self_ident(item));

    let mut callbacks = Vec::new();
    let mut fields = Vec::new();
    for impl_item in &item.items {
        let ImplItem::Fn(method) = impl_item else {
            continue;
        };
        let op = parse_op(&method.sig)?;
        let cb = format_ident!("{}_{}", prefix, op.method);
        callbacks.push(op_callback(self_ty, &path, &op, &cb));
        let field = &op.method;
        fields.push(quote!(#field: Some(#cb),));
    }

    Ok(quote! {
        #item

        #(#callbacks)*

        impl ::abi::__private::#provider_ident for #self_ty {
            const OPS: ::abi::#ops_ident = ::abi::#ops_ident {
                struct_size: ::std::mem::size_of::<::abi::#ops_ident>() as u32,
                abi_major: 1,
                abi_minor: 0,
                #(#fields)*
            };
        }
    })
}

struct ResolvedAspect {
    keyword: String,
    ops: Ident,
    provider: Ident,
    variant: Ident,
}

fn resolve_aspect(input: &Ident) -> Result<ResolvedAspect, syn::Error> {
    let lower = input.to_string().to_lowercase();
    let found = ASPECTS
        .iter()
        .copied()
        .find(|(_, ops)| aspect_variant(ops).eq_ignore_ascii_case(&lower));
    let Some((_, ops)) = found else {
        let valid = ASPECTS
            .iter()
            .copied()
            .map(|(_, ops)| aspect_variant(ops).to_lowercase())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(syn::Error::new_spanned(
            input,
            format!("unknown aspect `{input}`; valid aspects: {valid}"),
        ));
    };
    Ok(ResolvedAspect {
        keyword: aspect_variant(ops).to_lowercase(),
        ops: Ident::new(ops, Span::call_site()),
        provider: Ident::new(&provider_trait(ops), Span::call_site()),
        variant: Ident::new(aspect_variant(ops), Span::call_site()),
    })
}

fn parse_aspects(arr: &syn::ExprArray) -> Result<Vec<ResolvedAspect>, syn::Error> {
    if arr.elems.is_empty() {
        return Err(syn::Error::new_spanned(
            arr,
            "#[abi::plugin] requires at least one aspect in `aspects = [...]`",
        ));
    }
    if arr.elems.len() > ASPECTS.len() {
        return Err(syn::Error::new_spanned(
            arr,
            format!("#[abi::plugin] supports at most {} aspects", ASPECTS.len()),
        ));
    }
    let mut resolved = Vec::new();
    for elem in &arr.elems {
        let Expr::Path(p) = elem else {
            return Err(syn::Error::new_spanned(
                elem,
                "expected a bare aspect keyword, e.g. `model`",
            ));
        };
        if p.qself.is_some() || p.path.segments.len() != 1 {
            return Err(syn::Error::new_spanned(
                elem,
                "expected a bare aspect keyword, e.g. `model`",
            ));
        }
        let ident = &p.path.segments[0].ident;
        let aspect = resolve_aspect(ident)?;
        if resolved
            .iter()
            .any(|a: &ResolvedAspect| a.keyword == aspect.keyword)
        {
            return Err(syn::Error::new_spanned(
                ident,
                format!("duplicate aspect `{}`", aspect.keyword),
            ));
        }
        resolved.push(aspect);
    }
    Ok(resolved)
}

fn string_lit(expr: &Expr) -> Result<LitStr, syn::Error> {
    let Expr::Lit(lit) = expr else {
        return Err(syn::Error::new_spanned(expr, "expected a string literal"));
    };
    match &lit.lit {
        Lit::Str(s) => Ok(s.clone()),
        other => Err(syn::Error::new_spanned(other, "expected a string literal")),
    }
}

fn unknown_key(path: &syn::Path) -> syn::Error {
    syn::Error::new_spanned(
        path,
        "unknown #[abi::plugin] key; expected `name`, `version`, `description`, or `aspects`",
    )
}

struct PluginArgs {
    name: LitStr,
    version: LitStr,
    description: Option<LitStr>,
    aspects: Vec<ResolvedAspect>,
}

fn parse_plugin_args(attr: TokenStream2) -> Result<PluginArgs, syn::Error> {
    let metas = Punctuated::<Meta, Token![,]>::parse_terminated.parse2(attr)?;

    let mut name: Option<LitStr> = None;
    let mut version: Option<LitStr> = None;
    let mut description: Option<LitStr> = None;
    let mut aspects: Option<Vec<ResolvedAspect>> = None;

    for meta in metas {
        match meta {
            Meta::NameValue(nv) => {
                let key = nv
                    .path
                    .get_ident()
                    .map(Ident::to_string)
                    .unwrap_or_default();
                match key.as_str() {
                    "name" | "version" | "description" => {
                        let lit = string_lit(&nv.value)?;
                        match key.as_str() {
                            "name" => name = Some(lit),
                            "version" => version = Some(lit),
                            _ => description = Some(lit),
                        }
                    }
                    "aspects" => {
                        let Expr::Array(arr) = &nv.value else {
                            return Err(syn::Error::new_spanned(
                                &nv.value,
                                "expected an array literal of aspect keywords, e.g. `aspects = [model]`",
                            ));
                        };
                        aspects = Some(parse_aspects(arr)?);
                    }
                    _ => return Err(unknown_key(&nv.path)),
                }
            }
            Meta::List(list) => {
                if !list.path.is_ident("aspects") {
                    return Err(unknown_key(&list.path));
                }
                let expr: Expr = list.parse_args()?;
                let Expr::Array(arr) = expr else {
                    return Err(syn::Error::new_spanned(
                        &expr,
                        "expected an array literal of aspect keywords, e.g. `aspects = [model]`",
                    ));
                };
                aspects = Some(parse_aspects(&arr)?);
            }
            other => {
                return Err(syn::Error::new_spanned(
                    &other,
                    "expected `name = \"...\"`, `version = \"...\"`, `description = \"...\"`, or `aspects = [...]`",
                ));
            }
        }
    }

    let name = name.ok_or_else(|| {
        syn::Error::new(
            Span::call_site(),
            "#[abi::plugin] requires `name = \"...\"`",
        )
    })?;
    let version = version.ok_or_else(|| {
        syn::Error::new(
            Span::call_site(),
            "#[abi::plugin] requires `version = \"...\"`",
        )
    })?;
    let aspects = aspects.ok_or_else(|| {
        syn::Error::new(
            Span::call_site(),
            "#[abi::plugin] requires `aspects = [...]`",
        )
    })?;

    Ok(PluginArgs {
        name,
        version,
        description,
        aspects,
    })
}

fn expand_plugin(attr: TokenStream2, item: &ItemStruct) -> Result<TokenStream2, syn::Error> {
    if !item.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &item.generics,
            "#[abi::plugin] does not support generic plugin types",
        ));
    }

    let args = parse_plugin_args(attr)?;
    let ident = &item.ident;
    let self_ty = &item.ident;

    let create_fn = format_ident!("__abi_{}_create", ident);
    let destroy_fn = format_ident!("__abi_{}_destroy", ident);
    let aspects_static = format_ident!("__abi_{}_aspects", ident);
    let root_static = format_ident!("__abi_{}_root", ident);
    let sync_wrapper = format_ident!("__abi_{}_table", ident);

    let name_lit = LitByteStr::new(args.name.value().as_bytes(), args.name.span());
    let version_lit = LitByteStr::new(args.version.value().as_bytes(), args.version.span());
    let description = match &args.description {
        Some(desc) => {
            let lit = LitByteStr::new(desc.value().as_bytes(), desc.span());
            quote!(::abi::Str { ptr: #lit.as_ptr(), len: #lit.len() })
        }
        None => quote!(::abi::Str {
            ptr: ::std::ptr::null(),
            len: 0
        }),
    };

    let n = args.aspects.len();
    let aspect_entries = args.aspects.iter().map(|aspect| {
        let variant = &aspect.variant;
        let provider = &aspect.provider;
        let _ = &aspect.ops;
        quote! {
            ::abi::PluginAspectV1 {
                struct_size: ::std::mem::size_of::<::abi::PluginAspectV1>() as u32,
                aspect: ::abi::PluginAspect::#variant,
                ops_major: 1,
                ops_minor: 0,
                ops: ::std::ptr::from_ref(&<#self_ty as ::abi::__private::#provider>::OPS)
                    .cast::<::std::ffi::c_void>(),
            },
        }
    });

    // NOTE: `manja_plugin_root_v1` is intentionally not suffixed: one plugin root per
    // cdylib. Two `#[abi::plugin]` structs in one crate collide at link time by design.
    Ok(quote! {
        #item

        #[allow(non_snake_case)]
        unsafe extern "C" fn #create_fn(
            host: *const ::abi::HostOpsV1,
            config: *const ::abi::Value,
            out_instance: *mut *mut ::std::ffi::c_void,
            status: *mut ::abi::Status,
        ) {
            if status.is_null() {
                return;
            }
            if host.is_null() || config.is_null() || out_instance.is_null() {
                unsafe { (*status).code = ::abi::StatusCode::InvalidArgument; }
                return;
            }
            let result = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(
                || -> ::std::result::Result<#self_ty, ::abi::Status> {
                    let instance = <#self_ty>::init(unsafe { &*host }, unsafe { &*config })?;
                    fn assert_send<T: Send>(_: &T) {}
                    assert_send(&instance);
                    ::std::result::Result::Ok(instance)
                },
            ));
            match result {
                ::std::result::Result::Ok(::std::result::Result::Ok(instance)) => unsafe {
                    *out_instance = ::std::boxed::Box::into_raw(::std::boxed::Box::new(instance))
                        .cast::<::std::ffi::c_void>();
                    *status = ::abi::Status {
                        code: ::abi::StatusCode::Ok,
                        message: ::abi::Str { ptr: ::std::ptr::null(), len: 0 },
                        retryable: false,
                        details: ::std::ptr::null(),
                    };
                },
                ::std::result::Result::Ok(::std::result::Result::Err(error)) => unsafe {
                    *status = error
                },
                ::std::result::Result::Err(_) => unsafe {
                    (*status).code = ::abi::StatusCode::Panic
                },
            }
        }

        #[allow(non_snake_case)]
        unsafe extern "C" fn #destroy_fn(instance: *mut ::std::ffi::c_void) {
            if instance.is_null() {
                return;
            }
            let _ = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
                let instance = unsafe { ::std::boxed::Box::from_raw(instance.cast::<#self_ty>()) };
                instance.finalize();
            }));
        }

        #[allow(non_camel_case_types)]
        struct #sync_wrapper<T>(T);

        // SAFETY: the generated statics hold only function pointers, byte-string
        // pointers, and pointers to other generated statics; nothing is mutated.
        unsafe impl<T> Sync for #sync_wrapper<T> {}

        #[allow(non_upper_case_globals)]
        static #aspects_static: #sync_wrapper<[::abi::PluginAspectV1; #n]> =
            #sync_wrapper([
                #(#aspect_entries)*
            ]);

        #[allow(non_upper_case_globals)]
        static #root_static: #sync_wrapper<::abi::PluginRootV1> = #sync_wrapper(::abi::PluginRootV1 {
            struct_size: ::std::mem::size_of::<::abi::PluginRootV1>() as u32,
            abi_major: 1,
            abi_minor: 0,
            layout_hash: ::abi::LAYOUT_HASH,
            info: ::abi::PluginInfoV1 {
                name: ::abi::Str { ptr: #name_lit.as_ptr(), len: #name_lit.len() },
                version: ::abi::Str { ptr: #version_lit.as_ptr(), len: #version_lit.len() },
                description: #description,
                config_schema: ::abi::Str { ptr: ::std::ptr::null(), len: 0 },
            },
            create: Some(#create_fn),
            destroy: Some(#destroy_fn),
            aspects: ::std::ptr::addr_of!(#aspects_static.0).cast::<::abi::PluginAspectV1>(),
            aspects_len: #n,
        });

        #[unsafe(no_mangle)]
        pub extern "C" fn manja_plugin_root_v1(
            hello: *const ::abi::PluginHelloV1,
            status: *mut ::abi::Status,
        ) -> *const ::abi::PluginRootV1 {
            if status.is_null() {
                return ::std::ptr::null();
            }
            if hello.is_null() {
                unsafe { (*status).code = ::abi::StatusCode::InvalidArgument; }
                return ::std::ptr::null();
            }
            let hello = unsafe { &*hello };
            if (hello.struct_size as usize) < ::std::mem::size_of::<::abi::PluginHelloV1>()
                || hello.abi_major != 1
                || hello.layout_hash != ::abi::LAYOUT_HASH
            {
                unsafe {
                    *status = ::abi::Status {
                        code: ::abi::StatusCode::Unsupported,
                        message: ::abi::Str {
                            ptr: b"unsupported abi version or layout".as_ptr(),
                            len: b"unsupported abi version or layout".len(),
                        },
                        retryable: false,
                        details: ::std::ptr::null(),
                    };
                }
                return ::std::ptr::null();
            }
            unsafe {
                *status = ::abi::Status {
                    code: ::abi::StatusCode::Ok,
                    message: ::abi::Str { ptr: ::std::ptr::null(), len: 0 },
                    retryable: false,
                    details: ::std::ptr::null(),
                };
            }
            ::std::ptr::addr_of!(#root_static.0)
        }
    })
}

#[proc_macro_attribute]
pub fn driver(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return syn::Error::new(Span::call_site(), "#[abi::driver] does not take arguments")
            .to_compile_error()
            .into();
    }
    let input = syn::parse_macro_input!(item as ItemImpl);
    match expand_driver(&input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

#[proc_macro_attribute]
pub fn plugin(attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(item as ItemStruct);
    match expand_plugin(attr.into(), &input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}
