//! `#[derive(Command)]`: each variant a request, named in snake case (as
//! written under `verbatim`, or `name = ".."`), its fields read in order
//! by `piney_probe::Arg`, numbers in the field's radix (`hex`, `dec`), else
//! the variant's, else the enum's (decimal by default). A `flatten` variant
//! answers another such enum's requests; the enum is an `Arg` itself.
//! `#[derive(Arg)]` on a struct reads its fields in order: a record.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitStr};

/// The `#[command(..)]` settings of one item.
#[derive(Default)]
struct Opts {
    hex: Option<bool>,
    name: Option<String>,
    flatten: bool,
    verbatim: bool,
}

fn opts(attrs: &[syn::Attribute]) -> syn::Result<Opts> {
    let mut o = Opts::default();
    for a in attrs.iter().filter(|a| a.path().is_ident("command")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("hex") {
                o.hex = Some(true);
            } else if m.path.is_ident("dec") {
                o.hex = Some(false);
            } else if m.path.is_ident("name") {
                o.name = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("flatten") {
                o.flatten = true;
            } else if m.path.is_ident("verbatim") {
                o.verbatim = true;
            } else {
                return Err(m.error("expected hex, dec, name = \"..\", flatten or verbatim"));
            }
            Ok(())
        })?;
    }
    Ok(o)
}

fn radix(hex: bool) -> TokenStream {
    if hex { quote!(::piney_probe::Radix::Hex) } else { quote!(::piney_probe::Radix::Dec) }
}

/// `SkillStart` as `skill_start`.
fn snake(name: &str) -> String {
    let mut s = String::new();
    for (k, c) in name.chars().enumerate() {
        if c.is_uppercase() && k > 0 {
            s.push('_');
        }
        s.extend(c.to_lowercase());
    }
    s
}

/// `path` built from `fields`, each read by `arg`.
fn build(
    path: TokenStream,
    fields: &Fields,
    arg: impl Fn(&syn::Field) -> syn::Result<TokenStream>,
) -> syn::Result<TokenStream> {
    Ok(match fields {
        Fields::Unit => path,
        Fields::Unnamed(f) => {
            let args = f.unnamed.iter().map(arg).collect::<syn::Result<Vec<_>>>()?;
            quote!(#path(#(#args),*))
        }
        Fields::Named(f) => {
            let args = f
                .named
                .iter()
                .map(|f| {
                    let id = &f.ident;
                    arg(f).map(|a| quote!(#id: #a))
                })
                .collect::<syn::Result<Vec<_>>>()?;
            quote!(#path { #(#args),* })
        }
    })
}

pub(crate) fn command_impl(input: &DeriveInput) -> syn::Result<TokenStream> {
    let Data::Enum(e) = &input.data else { return Err(Error::new_spanned(input, "Command is for enums")) };
    let own = opts(&input.attrs)?;
    let hex = own.hex.unwrap_or(false);
    let name = &input.ident;
    let mut named = Vec::new();
    let mut flat = Vec::new();
    for v in &e.variants {
        let o = opts(&v.attrs)?;
        let vn = &v.ident;
        if o.flatten {
            let Fields::Unnamed(f) = &v.fields else { return Err(Error::new_spanned(v, "flatten takes one field")) };
            let ty = &f.unnamed.first().ok_or_else(|| Error::new_spanned(v, "flatten takes one field"))?.ty;
            flat.push(quote! {
                if let Some(r) = <#ty as ::piney_probe::Command>::parse_named(name, w) {
                    return Some(r.map(#name::#vn));
                }
            });
            continue;
        }
        let vhex = o.hex.unwrap_or(hex);
        let build = build(quote!(#name::#vn), &v.fields, |f| {
            let r = radix(opts(&f.attrs)?.hex.unwrap_or(vhex));
            Ok(quote!(match w.arg(#r) { Ok(v) => v, Err(e) => return Some(Err(e)) }))
        })?;
        let req = o.name.unwrap_or_else(|| if own.verbatim { vn.to_string() } else { snake(&vn.to_string()) });
        named.push(quote!(#req => Some(Ok(#build)),));
    }
    let (ig, tg, wc) = input.generics.split_for_impl();
    Ok(quote! {
        impl #ig ::piney_probe::Command for #name #tg #wc {
            fn parse_named(name: &str, w: &mut ::piney_probe::Words<'_>) -> Option<Result<Self, ::piney_probe::Error>> {
                let _ = &w;
                match name {
                    #(#named)*
                    _ => {
                        #(#flat)*
                        None
                    }
                }
            }
        }

        impl #ig ::piney_probe::Arg for #name #tg #wc {
            fn take(w: &mut ::piney_probe::Words<'_>, _: ::piney_probe::Radix) -> Result<Self, ::piney_probe::Error> {
                let name = w.word(stringify!(#name))?;
                <Self as ::piney_probe::Command>::parse_named(name, w)
                    .unwrap_or_else(|| Err(::piney_probe::Error::Unknown(name.into())))
            }
        }
    })
}

/// A struct's fields read in order, each in its own radix
/// (`#[command(hex)]`, `#[command(dec)]`), the struct's, or the caller's.
pub(crate) fn arg_impl(input: &DeriveInput) -> syn::Result<TokenStream> {
    let Data::Struct(s) = &input.data else { return Err(Error::new_spanned(input, "Arg is for structs")) };
    let own = opts(&input.attrs)?.hex;
    let name = &input.ident;
    let build = build(quote!(#name), &s.fields, |f| {
        let r = match opts(&f.attrs)?.hex.or(own) {
            Some(hex) => radix(hex),
            None => quote!(radix),
        };
        Ok(quote!(w.arg(#r)?))
    })?;
    // Every type parameter is read too.
    let mut generics = input.generics.clone();
    for p in generics.type_params_mut() {
        p.bounds.push(syn::parse_quote!(::piney_probe::Arg));
    }
    let (ig, tg, wc) = generics.split_for_impl();
    Ok(quote! {
        impl #ig ::piney_probe::Arg for #name #tg #wc {
            fn take(w: &mut ::piney_probe::Words<'_>, radix: ::piney_probe::Radix) -> Result<Self, ::piney_probe::Error> {
                let _ = (&w, radix);
                Ok(#build)
            }
        }
    })
}
