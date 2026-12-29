//! `#[derive(Load, Store)]` for the port's table types
//! (`piney_data::store`): the build's files are read by `Load` and written
//! by `Store` in the order the type declares its fields, so the generator and
//! the game cannot disagree on it. `#[derive(Command)]` (the `command`
//! module) reads a probe's requests.
//!
//! A struct is its fields in order. An enum is a tag, then the variant's
//! fields: its name (`#[store(name)]`, unit variants only) or a number
//! (`#[store(u8)]`, `#[store(u32)]`), the variant's `= n`, its
//! `#[store(tag = n)]`, or one past the variant before. A field with
//! `#[store(as = T)]` is stored as `T` and cast back.
//!
//! A field a player reads is marked with the room it has, and `Load` asks for
//! a mod's words for it (`piney_data::words`): `#[store(text)]` a line, or a
//! list of them; `#[store(lines)]` a list that is one text, of as many lines;
//! `#[store(lines = n)]` of at most `n`; `#[store(page)]` of any number.
//!
//! `#[store(fixed)]` marks a list the port reads as so many rows and no other
//! number: a mod changes its rows (`piney_data::edits`), not how many.

mod command;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Error, Expr, ExprLit, Fields, Ident, Lit, LitInt, Type, parse_macro_input};

/// How an enum's variant is told apart in the file.
enum Tag {
    Name,
    Num(Ident),
}

/// The `#[store(..)]` settings of one item.
#[derive(Default)]
struct Opts {
    name: bool,
    num: Option<Ident>,
    tag: Option<u64>,
    cast: Option<Type>,
    /// The room of a text a player reads (`piney_data::words::Room`).
    room: Option<TokenStream>,
    fixed: bool,
}

fn opts(attrs: &[syn::Attribute]) -> syn::Result<Opts> {
    let mut o = Opts::default();
    for a in attrs.iter().filter(|a| a.path().is_ident("store")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("name") {
                o.name = true;
            } else if m.path.is_ident("u8") || m.path.is_ident("u32") {
                o.num = m.path.get_ident().cloned();
            } else if m.path.is_ident("tag") {
                o.tag = Some(m.value()?.parse::<LitInt>()?.base10_parse()?);
            } else if m.path.is_ident("as") {
                o.cast = Some(m.value()?.parse()?);
            } else if m.path.is_ident("text") {
                o.room = Some(quote!(Line));
            } else if m.path.is_ident("lines") {
                let most =
                    if m.input.peek(syn::Token![=]) { m.value()?.parse::<LitInt>()?.base10_parse()? } else { 0usize };
                o.room = Some(quote!(Lines(#most)));
            } else if m.path.is_ident("page") {
                o.room = Some(quote!(Page));
            } else if m.path.is_ident("fixed") {
                o.fixed = true;
            } else {
                return Err(m.error("expected name, u8, u32, tag = n, as = T, text, lines, lines = n, page or fixed"));
            }
            Ok(())
        })?;
    }
    Ok(o)
}

/// A field read, as a `Result`, and written from `value` (a binding to it).
fn field(f: &syn::Field, value: &Ident) -> syn::Result<(TokenStream, TokenStream)> {
    let o = opts(&f.attrs)?;
    let (read, write) = match o.cast {
        Some(t) => {
            let ty = &f.ty;
            (
                quote!(<#t as ::piney_data::store::Load>::load(r).map(|v| v as #ty)),
                quote!(::piney_data::store::Store::store(&(*#value as #t), out);),
            )
        }
        None => (quote!(::piney_data::store::Load::load(r)), quote!(::piney_data::store::Store::store(#value, out);)),
    };
    let read = match o.room {
        Some(room) => quote!(#read.map(|v| r.say(v, ::piney_data::words::Room::#room))),
        None => read,
    };
    let read = if o.fixed { quote!({ r.fixed(); #read }) } else { read };
    // A text's place is the names and rows down to it.
    let read = match f.ident.as_ref().map(Ident::to_string) {
        Some(name) => quote!(r.under(::piney_data::words::Step::Name(#name), |r| #read)),
        None => read,
    };
    Ok((read, write))
}

/// `fs` as the constructor reading them in order, the pattern binding them
/// (`f0`, `f1` ..), and the statements writing them from those bindings. One
/// without a name goes by its place; a struct's only one is the struct.
fn fields(path: TokenStream, fs: &Fields, variant: bool) -> syn::Result<(TokenStream, TokenStream, TokenStream)> {
    let mut reads = Vec::new();
    let mut names = Vec::new();
    let mut writes = Vec::new();
    for (i, f) in fs.iter().enumerate() {
        let b = format_ident!("f{i}");
        let (read, write) = field(f, &b)?;
        writes.push(write);
        match &f.ident {
            Some(n) => {
                reads.push(quote!(#n: #read?));
                names.push(quote!(#n: #b));
            }
            None => {
                reads.push(if variant || fs.len() > 1 {
                    quote!(r.part(::piney_data::words::Step::Row(#i), |r| #read)?)
                } else {
                    quote!(#read?)
                });
                names.push(quote!(#b));
            }
        }
    }
    Ok(match fs {
        Fields::Named(_) => (quote!(#path { #(#reads),* }), quote!(#path { #(#names),* }), quote!(#(#writes)*)),
        Fields::Unnamed(_) => (quote!(#path ( #(#reads),* )), quote!(#path ( #(#names),* )), quote!(#(#writes)*)),
        Fields::Unit => (path.clone(), path, quote!()),
    })
}

/// Each variant's tag, as Rust numbers its discriminants unless
/// `#[store(tag = n)]` says otherwise.
fn tags(e: &syn::DataEnum) -> syn::Result<Vec<u64>> {
    let mut next = 0u64;
    let mut out = Vec::new();
    for v in &e.variants {
        let t = match (opts(&v.attrs)?.tag, &v.discriminant) {
            (Some(t), _) => t,
            (None, Some((_, Expr::Lit(ExprLit { lit: Lit::Int(i), .. })))) => i.base10_parse()?,
            (None, Some((_, d))) => return Err(Error::new(d.span(), "a discriminant the derive can read: a number")),
            (None, None) => next,
        };
        out.push(t);
        next = t + 1;
    }
    Ok(out)
}

fn tag_kind(input: &DeriveInput) -> syn::Result<Tag> {
    let o = opts(&input.attrs)?;
    match (o.name, o.num) {
        (true, None) => Ok(Tag::Name),
        (false, Some(n)) => Ok(Tag::Num(n)),
        _ => Err(Error::new(input.ident.span(), "an enum needs #[store(name)], #[store(u8)] or #[store(u32)]")),
    }
}

fn load_impl(input: &DeriveInput) -> syn::Result<TokenStream> {
    let name = &input.ident;
    let what = name.to_string();
    let body = match &input.data {
        Data::Struct(s) => fields(quote!(#name), &s.fields, false)?.0,
        Data::Enum(e) => {
            let mut arms = Vec::new();
            match tag_kind(input)? {
                Tag::Name => {
                    let mut names = Vec::new();
                    for (i, v) in (0u64..).zip(&e.variants) {
                        let (vn, s) = (&v.ident, v.ident.to_string());
                        names.push(quote!((#s, #i)));
                        arms.push(quote!(#i => #name::#vn,));
                    }
                    quote! {
                        {
                            const NAMES: &[(&str, u64)] = &[#(#names),*];
                            let own = r.plain::<&str>()?;
                            let Some(own) = NAMES.iter().find(|n| n.0 == own) else {
                                return Err(r.bad(#what, own));
                            };
                            match r.variant(own.1, NAMES) {
                                #(#arms)*
                                other => return Err(r.bad(#what, other)),
                            }
                        }
                    }
                }
                Tag::Num(t) => {
                    let bare = e.variants.iter().all(|v| v.fields.is_empty());
                    let mut names = Vec::new();
                    for (v, tag) in e.variants.iter().zip(tags(e)?) {
                        let (vn, s) = (&v.ident, v.ident.to_string());
                        let (read, ..) = fields(quote!(#name::#vn), &v.fields, true)?;
                        names.push(quote!((#s, #tag)));
                        arms.push(if bare { quote!(#tag => #read,) } else { quote!(#tag => { r.kind(#s); #read }) });
                    }
                    let tag = quote!(u64::from(r.plain::<#t>()?));
                    let tag = if bare {
                        quote! {{
                            let own = #tag;
                            if [#(#names),*].iter().all(|n: &(&str, u64)| n.1 != own) {
                                return Err(r.bad(#what, own));
                            }
                            r.variant(own, &[#(#names),*])
                        }}
                    } else {
                        tag
                    };
                    quote! {
                        match #tag {
                            #(#arms)*
                            other => return Err(r.bad(#what, other)),
                        }
                    }
                }
            }
        }
        Data::Union(_) => return Err(Error::new(name.span(), "no Load for a union")),
    };
    let (ig, tg, wc) = input.generics.split_for_impl();
    Ok(quote! {
        impl #ig ::piney_data::store::Load for #name #tg #wc {
            fn load(r: &mut ::piney_data::store::Reader) -> ::piney_data::Result<Self> {
                Ok(#body)
            }
        }
    })
}

fn store_impl(input: &DeriveInput) -> syn::Result<TokenStream> {
    let name = &input.ident;
    let body = match &input.data {
        Data::Struct(s) => {
            let (_, pat, writes) = fields(quote!(#name), &s.fields, false)?;
            quote! { let #pat = self; #writes }
        }
        Data::Enum(e) => {
            let kind = tag_kind(input)?;
            let mut arms = Vec::new();
            let tags = match kind {
                Tag::Name => vec![0; e.variants.len()],
                Tag::Num(_) => tags(e)?,
            };
            for (v, tag) in e.variants.iter().zip(tags) {
                let vn = &v.ident;
                let (_, pat, writes) = fields(quote!(#name::#vn), &v.fields, true)?;
                let head = match &kind {
                    Tag::Name => {
                        let s = vn.to_string();
                        quote!(::piney_data::store::Store::store(&#s, out);)
                    }
                    Tag::Num(t) => {
                        let lit = proc_macro2::Literal::u64_unsuffixed(tag);
                        quote!(::piney_data::store::Store::store(&(#lit as #t), out);)
                    }
                };
                arms.push(quote!(#pat => { #head #writes }));
            }
            quote! { match self { #(#arms)* } }
        }
        Data::Union(_) => return Err(Error::new(name.span(), "no Store for a union")),
    };
    let (ig, tg, wc) = input.generics.split_for_impl();
    Ok(quote! {
        impl #ig ::piney_data::store::Store for #name #tg #wc {
            fn store(&self, out: &mut ::std::vec::Vec<u8>) {
                #body
            }
        }
    })
}

/// `piney_data::store::Load`, reading the fields in declaration order.
#[proc_macro_derive(Load, attributes(store))]
pub fn derive_load(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    load_impl(&input).unwrap_or_else(Error::into_compile_error).into()
}

/// `piney_data::store::Store`, writing what `Load` reads.
#[proc_macro_derive(Store, attributes(store))]
pub fn derive_store(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    store_impl(&input).unwrap_or_else(Error::into_compile_error).into()
}

/// `piney_probe::Command`: a probe's requests, read from a line.
#[proc_macro_derive(Command, attributes(command))]
pub fn derive_command(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    command::command_impl(&input).unwrap_or_else(Error::into_compile_error).into()
}

/// A probe request's record: its fields read in order. See [`command`].
#[proc_macro_derive(Arg, attributes(command))]
pub fn derive_arg(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    command::arg_impl(&input).unwrap_or_else(Error::into_compile_error).into()
}
