//! Named configuration factories. The attribute emits no link-time registration.
use super::*;

pub(crate) fn owner(sdk: &Tokens) -> Tokens {
    // Keep the declaration relative to the consuming crate, even in a Cargo workspace.
    // A handler outside the component tree can still be used with an explicit builder.
    let path = proc_macro::Span::call_site().local_file().and_then(|file| {
        let root = std::env::var_os("CARGO_MANIFEST_DIR")?;
        let relative = file
            .canonicalize()
            .ok()?
            .strip_prefix(std::path::PathBuf::from(root).canonicalize().ok()?)
            .ok()?
            .to_path_buf();
        let path = relative
            .strip_prefix("src/agent360_src")
            .ok()?
            .to_str()?
            .replace('\\', "/");
        Some(path)
    });
    let source = if let Some(path) = path {
        quote!(#sdk::project_source!(#path))
    } else {
        quote!(#sdk::ProjectSource::new(file!(),""))
    };
    quote! { pub fn source() -> #sdk::ProjectSource { #source } }
}

pub(crate) fn factory(args: TokenStream, item: TokenStream, kind: &str) -> TokenStream {
    let f = parse_macro_input!(item as ItemFn);
    let args =
        parse_macro_input!(args with Punctuated::<syn::MetaNameValue,Token![,]>::parse_terminated);
    expand(args, f, kind)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

pub(crate) fn expand(
    args: Punctuated<syn::MetaNameValue, Token![,]>,
    f: ItemFn,
    kind: &str,
) -> syn::Result<Tokens> {
    let signature = &f.sig;
    if !signature.inputs.is_empty()
        || signature.asyncness.is_some()
        || signature.unsafety.is_some()
        || signature.abi.is_some()
        || signature.variadic.is_some()
        || !signature.generics.params.is_empty()
        || signature.generics.where_clause.is_some()
    {
        return Err(syn::Error::new(
            signature.span(),
            "component factories must be safe synchronous functions without arguments or generics",
        ));
    }
    let ReturnType::Type(_, output) = &signature.output else {
        return Err(syn::Error::new(
            signature.span(),
            "provide a typed component return value",
        ));
    };
    let vis = &f.vis;
    let ident = &signature.ident;
    let mut sdk = quote!(::agent360_sdk);
    let mut name = None;
    let mut seen = std::collections::BTreeSet::new();
    for arg in args {
        let option = arg
            .path
            .get_ident()
            .map(ToString::to_string)
            .unwrap_or_default();
        if !seen.insert(option.clone()) {
            return Err(syn::Error::new(arg.span(), "duplicate component option"));
        }
        match option.as_str() {
            "name" => name = Some(arg.value),
            "sdk" if matches!(arg.value, Expr::Path(_)) => {
                let value = arg.value;
                sdk = quote!(#value);
            }
            _ => return Err(syn::Error::new(arg.span(), "expected name or sdk")),
        }
    }
    let name = name.ok_or_else(|| syn::Error::new(ident.span(), "provide a stable name"))?;
    let owner = owner(&sdk);
    let method = quote::format_ident!("select_{}", kind);
    let endpoint = match kind {
        "processor" => quote! {
            pub fn attachment()->#sdk::Result<#sdk::authoring::AttachedProcessor>{
                Ok(#sdk::authoring::AttachedProcessor::new(module_path!(),definition()?))
            }
        },
        "trigger" => quote! {pub const TRIGGER_ID:&str=NAME;},
        "workflow" => quote! {pub const WORKFLOW_ID:&str=NAME;},
        _ => Tokens::new(),
    };
    let (ty, value) = match result_type(&signature.output) {
        Ok(t) => (t, quote!(super::#ident()?)),
        Err(_) => (output.as_ref(), quote!(super::#ident())),
    };
    Ok(quote! {
        #f
        #vis mod #ident {
            #[allow(unused_imports)]
            use super::*;
            #owner
            pub const NAME:&str=#name;
            #endpoint
            pub fn definition()->#sdk::Result<#sdk::authoring::Named<#ty>> {
                Ok(#sdk::authoring::Named::new(NAME,source(),#value))
            }
            pub fn #method(builder:#sdk::ProjectBuilder)->#sdk::Result<#sdk::ProjectBuilder> {
                definition()?.#method(builder)
            }
        }
    })
}
