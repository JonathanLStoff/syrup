//! Derive macros for plugin parameters.
#![forbid(unsafe_code)]

use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::meta::ParseNestedMeta;
use syn::spanned::Spanned;
use syn::{
    Data, DeriveInput, Error, Expr, Field, Fields, Generics, LitStr, Result, Variant,
    parse_macro_input,
};

/// Makes the definitions and handles of plugin parameters from a struct.
///
/// ```ignore
/// #[derive(Params)]
/// struct GainParams {
///     #[param(id = "gain", range = -60.0..=12.0, default = 0.0, unit = "dB")]
///     gain: Param<f32>,
///     #[param(id = "bypass", default = false, bypass)]
///     bypass: Param<bool>,
///     #[nested(id_prefix = "low.", group = "Low Band")]
///     low: BandParams,
/// }
/// ```
///
/// `#[param(...)]` takes `id` and `default`, and `range` for numbers. The rest is optional: `name`
/// (made from the field name when missing), `unit`, `group`, `decimals`, `centre` for the value at
/// the middle of the control, `modulation`, `bypass`, `ui_only`, `not_automatable` and `restarts`.
///
/// `#[nested]` takes another struct with parameters. `id_prefix` goes in front of its ids, and
/// `group` is for its parameters that name no group.
#[proc_macro_derive(Params, attributes(param, nested))]
pub fn derive_params(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    params(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Lets a parameter choose from an enum.
///
/// The variants keep their order in saved sessions, so new ones go to the end. People see the
/// variant's name, or the text in `#[name = "..."]`.
#[proc_macro_derive(ParamChoice, attributes(name))]
pub fn derive_param_choice(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    choice(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn root() -> TokenStream {
    let find = |name: &str| {
        crate_name(name).ok().map(|found| match found {
            FoundCrate::Itself => quote!(crate),
            FoundCrate::Name(name) => {
                let name = format_ident!("{name}");
                quote!(::#name)
            }
        })
    };
    if let Some(found) = find("syrup-audio-processors-headless") {
        return found;
    }
    let syrup = find("syrup").unwrap_or_else(|| quote!(::syrup));
    quote!(#syrup::processors)
}

/// "cutoff_low" and "CutoffLow" become "Cutoff Low".
fn readable(name: &str) -> String {
    let mut text = String::new();
    let mut is_start = true;
    let mut was_lower = false;
    for letter in name.trim_start_matches("r#").chars() {
        if letter == '_' {
            is_start = true;
            continue;
        }
        let is_word = is_start || (letter.is_uppercase() && was_lower);
        if is_word && !text.is_empty() {
            text.push(' ');
        }
        if is_word {
            text.extend(letter.to_uppercase());
        } else {
            text.push(letter);
        }
        is_start = false;
        was_lower = letter.is_lowercase() || letter.is_ascii_digit();
    }
    text
}

fn refuse_generics(generics: &Generics) -> Result<()> {
    if generics.params.is_empty() {
        return Ok(());
    }
    Err(Error::new(generics.span(), "this must not have generics"))
}

fn set<T>(slot: &mut Option<T>, meta: &ParseNestedMeta<'_>, value: T) -> Result<()> {
    if slot.is_some() {
        return Err(meta.error("this is here twice"));
    }
    *slot = Some(value);
    Ok(())
}

#[derive(Default)]
struct Options {
    id: Option<LitStr>,
    name: Option<LitStr>,
    default: Option<Expr>,
    range: Option<Expr>,
    /// Calls that change the finished definition.
    changes: Vec<TokenStream>,
}

fn options(field: &Field) -> Result<Option<Options>> {
    let mut attributes = field.attrs.iter();
    let Some(attribute) = attributes.find(|attribute| attribute.path().is_ident("param")) else {
        return Ok(None);
    };
    let mut options = Options::default();
    attribute.parse_nested_meta(|meta| {
        let Some(key) = meta.path.get_ident().map(ToString::to_string) else {
            return Err(meta.error("this is not an option of a parameter"));
        };
        let change = match key.as_str() {
            "id" => return set(&mut options.id, &meta, meta.value()?.parse()?),
            "name" => return set(&mut options.name, &meta, meta.value()?.parse()?),
            "default" => return set(&mut options.default, &meta, meta.value()?.parse()?),
            "range" => return set(&mut options.range, &meta, meta.value()?.parse()?),
            "unit" | "group" | "decimals" => {
                let value: Expr = meta.value()?.parse()?;
                let method = format_ident!("{key}");
                quote!(.#method(#value))
            }
            "centre" => {
                let value: Expr = meta.value()?.parse()?;
                quote!(.centred_on(f64::from(#value)))
            }
            "modulation" => {
                let value: Expr = meta.value()?.parse()?;
                quote!(.modulation(#value))
            }
            "ui_only" => quote!(.ui_only()),
            "not_automatable" => quote!(.not_automatable()),
            "restarts" => quote!(.restarts()),
            "bypass" => quote!(.as_bypass()),
            _ => return Err(meta.error("this is not an option of a parameter")),
        };
        options.changes.push(change);
        Ok(())
    })?;
    if options.id.is_none() {
        return Err(Error::new(
            attribute.span(),
            "a parameter needs an `id`. Saved sessions use it, so it must never change after release",
        ));
    }
    if options.default.is_none() {
        return Err(Error::new(
            attribute.span(),
            "a parameter needs a `default`",
        ));
    }
    Ok(Some(options))
}

#[derive(Default)]
struct Nested {
    prefix: Option<LitStr>,
    group: Option<LitStr>,
}

fn nested(field: &Field) -> Result<Option<Nested>> {
    let mut attributes = field.attrs.iter();
    let Some(attribute) = attributes.find(|attribute| attribute.path().is_ident("nested")) else {
        return Ok(None);
    };
    let mut nested = Nested::default();
    if matches!(attribute.meta, syn::Meta::Path(_)) {
        return Ok(Some(nested));
    }
    attribute.parse_nested_meta(|meta| {
        if meta.path.is_ident("id_prefix") {
            set(&mut nested.prefix, &meta, meta.value()?.parse()?)
        } else if meta.path.is_ident("group") {
            set(&mut nested.group, &meta, meta.value()?.parse()?)
        } else {
            Err(meta.error("this is not an option of nested parameters"))
        }
    })?;
    Ok(Some(nested))
}

fn params(input: &DeriveInput) -> Result<TokenStream> {
    refuse_generics(&input.generics)?;
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(input.span(), "`Params` works on structs only"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new(
            input.span(),
            "`Params` works on structs with named fields only",
        ));
    };
    let root = root();
    let mut specs = Vec::new();
    let mut handles = Vec::new();
    let mut ids: Vec<LitStr> = Vec::new();
    for field in &fields.named {
        let Some(name) = &field.ident else {
            continue;
        };
        let kind = &field.ty;
        match (options(field)?, nested(field)?) {
            (Some(options), None) => {
                let Options {
                    id,
                    name: label,
                    default,
                    range,
                    changes,
                } = options;
                if let Some(id) = &id {
                    if ids.iter().any(|other| other.value() == id.value()) {
                        return Err(Error::new(id.span(), "another parameter has this id"));
                    }
                    ids.push(id.clone());
                }
                let label =
                    label.unwrap_or_else(|| LitStr::new(&readable(&name.to_string()), name.span()));
                let span = kind.span();
                let made = if let Some(range) = range {
                    quote::quote_spanned!(span=>
                        <#kind as #root::ParamField>::ranged(&id, #label, #range, #default)
                    )
                } else {
                    quote::quote_spanned!(span=>
                        <#kind as #root::ParamField>::fixed(&id, #label, #default)
                    )
                };
                specs.push(quote! {
                    let id = ::std::format!("{}{}", prefix, #id);
                    specs.push(#made #(#changes)*);
                });
                handles.push(quote! {
                    #name: <#kind>::attach(store, &::std::format!("{}{}", prefix, #id))
                });
            }
            (None, Some(Nested { prefix, group })) => {
                let prefix = prefix.unwrap_or_else(|| LitStr::new("", Span::call_site()));
                let group = group.map(|group| {
                    quote! {
                        for spec in &mut inner {
                            if spec.group.is_empty() {
                                spec.group = ::std::string::String::from(#group);
                            }
                        }
                    }
                });
                specs.push(quote! {
                    #[allow(unused_mut)]
                    let mut inner = <#kind as #root::Params>::specs_with(
                        &::std::format!("{}{}", prefix, #prefix),
                    );
                    #group
                    specs.append(&mut inner);
                });
                handles.push(quote! {
                    #name: <#kind as #root::Params>::attach_with(
                        store,
                        &::std::format!("{}{}", prefix, #prefix),
                    )
                });
            }
            (Some(_), Some(_)) => {
                return Err(Error::new(
                    field.span(),
                    "a field is either `#[param(...)]` or `#[nested]`",
                ));
            }
            (None, None) => {
                return Err(Error::new(
                    field.span(),
                    "this field needs `#[param(...)]` or `#[nested]`",
                ));
            }
        }
    }
    let name = &input.ident;
    Ok(quote! {
        #[automatically_derived]
        impl #root::Params for #name {
            fn specs_with(prefix: &str) -> ::std::vec::Vec<#root::ParamSpec> {
                let mut specs = ::std::vec::Vec::new();
                #(#specs)*
                specs
            }

            fn attach_with(store: &#root::ParamStore, prefix: &str) -> Self {
                Self { #(#handles),* }
            }
        }
    })
}

fn choice_name(variant: &Variant) -> Result<LitStr> {
    for attribute in &variant.attrs {
        if attribute.path().is_ident("name") {
            let value = &attribute.meta.require_name_value()?.value;
            return syn::parse2(quote!(#value));
        }
    }
    let name = readable(&variant.ident.to_string());
    Ok(LitStr::new(&name, variant.ident.span()))
}

fn choice(input: &DeriveInput) -> Result<TokenStream> {
    refuse_generics(&input.generics)?;
    let Data::Enum(data) = &input.data else {
        return Err(Error::new(
            input.span(),
            "`ParamChoice` works on enums only",
        ));
    };
    if data.variants.len() < 2 {
        return Err(Error::new(input.span(), "a choice needs two variants"));
    }
    let mut choices = Vec::new();
    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(Error::new(variant.span(), "a choice must not hold data"));
        }
        let (name, label) = (&variant.ident, choice_name(variant)?);
        choices.push(quote!((Self::#name, #label)));
    }
    let (root, name) = (root(), &input.ident);
    Ok(quote! {
        #[automatically_derived]
        impl #root::ParamChoice for #name {
            const CHOICES: &'static [(Self, &'static str)] = &[#(#choices),*];
        }
    })
}
