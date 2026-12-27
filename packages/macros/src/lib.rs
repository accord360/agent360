//! The single implementation home for Agent360 authoring macros.
use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{
    Expr, FnArg, GenericArgument, ItemFn, PathArguments, ReturnType, Token, Type,
    parse::{Parse, ParseStream},
    parse_macro_input,
    punctuated::Punctuated,
    spanned::Spanned,
};

mod factory;
macro_rules! factory_attributes {
    ($($kind:ident),* $(,)?) => {
        $(
            #[proc_macro_attribute]
            pub fn $kind(args:TokenStream,item:TokenStream) -> TokenStream {
                factory::factory(args,item,stringify!($kind))
            }
        )*
    }
}

factory_attributes!(
    memory,
    storage,
    data_table,
    sandbox,
    workspace,
    channel,
    mcp_server,
    connected_app,
    skill,
    processor,
    notification,
    trigger,
    model_profile,
    observability
);

#[derive(Clone, Copy)]
enum Kind {
    Tool,
    Step,
    Agent,
    Workflow,
}

#[proc_macro_attribute]
pub fn tool(args: TokenStream, item: TokenStream) -> TokenStream {
    if args.to_string() == "args" {
        let f = parse_macro_input!(item as ItemFn);
        return named_args(f)
            .unwrap_or_else(syn::Error::into_compile_error)
            .into();
    }
    attribute(Kind::Tool, args, item)
}
#[proc_macro_attribute]
pub fn step(args: TokenStream, item: TokenStream) -> TokenStream {
    let options = parse_macro_input!(args with Punctuated::<syn::Meta,Token![,]>::parse_terminated);
    let mut args = Punctuated::new();
    for option in options {
        match option {
            syn::Meta::NameValue(arg) => args.push(arg),
            syn::Meta::Path(path) if path.is_ident("isolated_test") => {
                args.push(syn::parse_quote!(isolated_test = true))
            }
            _ => {
                return syn::Error::new(
                    option.span(),
                    "expected a named step option or isolated_test",
                )
                .into_compile_error()
                .into();
            }
        }
    }
    expand(Kind::Step, args, parse_macro_input!(item as ItemFn))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
#[proc_macro_attribute]
pub fn agent(args: TokenStream, item: TokenStream) -> TokenStream {
    attribute(Kind::Agent, args, item)
}
#[proc_macro_attribute]
pub fn workflow(args: TokenStream, item: TokenStream) -> TokenStream {
    attribute(Kind::Workflow, args, item)
}

fn doc_text(function: &ItemFn) -> String {
    function
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("doc"))
        .filter_map(|a| {
            if let syn::Meta::NameValue(value) = &a.meta
                && let Expr::Lit(lit) = &value.value
                && let syn::Lit::Str(text) = &lit.lit
            {
                Some(text.value().trim().to_owned())
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn named_args(f: ItemFn) -> syn::Result<Tokens> {
    let sig = &f.sig;
    if sig.asyncness.is_some()
        || sig.unsafety.is_some()
        || sig.abi.is_some()
        || sig.variadic.is_some()
        || !sig.generics.params.is_empty()
        || sig.generics.where_clause.is_some()
    {
        return Err(syn::Error::new(
            sig.span(),
            "tools require a safe synchronous nongeneric function",
        ));
    }
    let mut names = Vec::new();
    let mut types = Vec::new();
    for input in &sig.inputs {
        let FnArg::Typed(arg) = input else {
            return Err(syn::Error::new(
                input.span(),
                "tool arguments must be named values",
            ));
        };
        let syn::Pat::Ident(pat) = &*arg.pat else {
            return Err(syn::Error::new(arg.span(), "expected a named argument"));
        };
        if pat.by_ref.is_some() || pat.subpat.is_some() || matches!(*arg.ty, Type::Reference(_)) {
            return Err(syn::Error::new(
                arg.span(),
                "expected an owned tool argument",
            ));
        }
        names.push(&pat.ident);
        types.push(&arg.ty);
    }
    let name = &sig.ident;
    let vis = &f.vis;
    let key = name.to_string().trim_start_matches("r#").to_owned();
    let description = doc_text(&f);
    let owner = factory::owner(&quote!(::agent360_sdk));
    let call = quote!(super::#name(#(args.#names),*));
    let (output, body) = match result_type(&sig.output) {
        Ok(out) => (quote!(#out), quote!(#call)),
        Err(_) => {
            let ReturnType::Type(_, ty) = &sig.output else {
                return Err(syn::Error::new(
                    sig.span(),
                    "tool requires an explicit output type",
                ));
            };
            (quote!(#ty), quote!(Ok(#call)))
        }
    };
    Ok(quote! {
        #f
        #vis mod #name {
            #[allow(unused_imports)]
            use super::*;
            #[derive(::agent360_sdk::__serde::Deserialize,::agent360_sdk::JsonSchema)]
            #[serde(crate="::agent360_sdk::__serde",deny_unknown_fields)]
            #[schemars(crate="::agent360_sdk::schema")]
            pub struct Arguments {#(pub #names:#types),*}
            #owner
            pub fn definition() -> ::agent360_sdk::authoring::Tool<Arguments,#output> {
                ::agent360_sdk::authoring::Tool::new(#key,#description,|args:Arguments| -> ::agent360_sdk::Result<#output>{#body})
            }
            pub fn metadata()->::agent360_sdk::ComponentMetadata{
                ::agent360_sdk::function_authoring::component_metadata::<Arguments,#output>(#key,#description)
            }
            pub fn attachment()->::agent360_sdk::authoring::AgentTool {
                ::agent360_sdk::authoring::AgentTool::new(module_path!(),source(),register())
            }
            pub fn tool()->(::std::string::String,::std::sync::Arc<dyn ::agent360_sdk::Tool>){ register() }
            pub fn register()->(::std::string::String,::std::sync::Arc<dyn ::agent360_sdk::Tool>){
                definition().registration()
            }
        }
    })
}

fn attribute(kind: Kind, args: TokenStream, item: TokenStream) -> TokenStream {
    let args =
        parse_macro_input!(args with Punctuated::<syn::MetaNameValue, Token![,]>::parse_terminated);
    let function = parse_macro_input!(item as ItemFn);
    if function.sig.inputs.is_empty() && matches!(kind, Kind::Agent | Kind::Workflow) {
        return factory::expand(
            args,
            function,
            if matches!(kind, Kind::Agent) {
                "agent"
            } else {
                "workflow"
            },
        )
        .unwrap_or_else(syn::Error::into_compile_error)
        .into();
    }
    expand(kind, args, function)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(
    kind: Kind,
    args: Punctuated<syn::MetaNameValue, Token![,]>,
    function: ItemFn,
) -> syn::Result<Tokens> {
    let signature = &function.sig;
    if signature.asyncness.is_some()
        || signature.unsafety.is_some()
        || signature.constness.is_some()
        || signature.abi.is_some()
        || signature.variadic.is_some()
        || !signature.generics.params.is_empty()
        || signature.generics.where_clause.is_some()
    {
        return Err(syn::Error::new(
            signature.span(),
            "Agent360 handlers must be synchronous, safe, nongeneric Rust functions",
        ));
    }
    let count = signature.inputs.len();
    let valid = match kind {
        Kind::Tool => (1..=2).contains(&count),
        Kind::Agent => count == 2,
        _ => (1..=2).contains(&count),
    };
    if !valid {
        return Err(syn::Error::new(
            signature.inputs.span(),
            "expected one owned input parameter, plus a context parameter for agents (optional for tools/steps/workflows)",
        ));
    }
    let input = match &signature.inputs[0] {
        FnArg::Typed(argument) if !matches!(*argument.ty, Type::Reference(_)) => &argument.ty,
        argument => {
            return Err(syn::Error::new(
                argument.span(),
                "component input must be an owned typed parameter, not self or a reference",
            ));
        }
    };
    if count == 2
        && !matches!(&signature.inputs[1], FnArg::Typed(argument) if matches!(*argument.ty, Type::Reference(_)))
    {
        return Err(syn::Error::new(
            signature.inputs[1].span(),
            "second parameter must borrow the component context",
        ));
    }
    let output = result_type(&signature.output)?;
    let name = &signature.ident;
    let visibility = &function.vis;
    let default_name = name.to_string().trim_start_matches("r#").to_owned();
    let description = doc_text(&function);
    let mut key = quote!(#default_name);
    let mut description = quote!(#description);
    let mut sdk = quote!(::agent360_sdk);
    let mut isolated = false;
    let mut effect = None;
    let mut approval = None;
    let mut seen = std::collections::BTreeSet::new();
    for option in args {
        let Some(option_name) = option.path.get_ident() else {
            return Err(syn::Error::new(
                option.span(),
                "expected name, description or sdk",
            ));
        };
        if !seen.insert(option_name.to_string()) {
            return Err(syn::Error::new(option.span(), "duplicate authoring option"));
        }
        let value = &option.value;
        match option_name.to_string().as_str() {
            "effect"
                if (matches!(kind, Kind::Tool) || matches!(kind, Kind::Step) && count == 1) =>
            {
                effect = Some(quote!(.effect(#value)));
            }
            "require_approval"
                if (matches!(kind, Kind::Tool) || matches!(kind, Kind::Step) && count == 1) =>
            {
                if !matches!(value,Expr::Lit(syn::ExprLit{lit:syn::Lit::Bool(v),..}) if v.value) {
                    return Err(syn::Error::new(
                        value.span(),
                        "require_approval must be true when present",
                    ));
                }
                approval = Some(quote!(.require_approval()));
            }
            "isolated_test" if matches!(kind, Kind::Step) && count == 1 => {
                let Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Bool(value),
                    ..
                }) = value
                else {
                    return Err(syn::Error::new(
                        value.span(),
                        "isolated_test expects a boolean",
                    ));
                };
                isolated = value.value;
            }
            "name" | "description" => {
                if option_name == "name" {
                    if let Expr::Lit(lit) = value
                        && let syn::Lit::Str(text) = &lit.lit
                        && text.value().trim().is_empty()
                    {
                        return Err(syn::Error::new(
                            text.span(),
                            "component name must not be blank",
                        ));
                    }
                    key = quote!(#value);
                } else {
                    description = quote!(#value);
                }
            }
            "sdk" => {
                let Expr::Path(path) = value else {
                    return Err(syn::Error::new(
                        value.span(),
                        "sdk must be a path to the Agent360 SDK",
                    ));
                };
                sdk = quote!(#path);
            }
            _ => {
                return Err(syn::Error::new(
                    option.span(),
                    "unknown authoring option; use name, description or sdk",
                ));
            }
        }
    }
    let owner = if proc_macro::is_available() {
        factory::owner(&sdk)
    } else {
        Tokens::new()
    };
    let handler = if count == 2 {
        quote!(super::#name)
    } else {
        quote!(|input, _context| super::#name(input))
    };
    let typed_step = quote! {
            pub fn step(effect:#sdk::Effect) -> #sdk::TypedStep<#input,#output> {
                #sdk::TypedStep::from_handler(effect, |options| {
                    #sdk::function_authoring::function_step::<#input,#output>(metadata(), #handler, options)
                })
            }
    };
    let declaration = if matches!(kind, Kind::Step) && count == 1 {
        let test = isolated.then(
            || quote!(.isolated_test(|input| #sdk::authoring::isolated_call(input,super::#name))),
        );
        quote! {
            pub fn definition()->#sdk::authoring::WorkflowStep<#input,#output> {
                #sdk::authoring::WorkflowStep::new(#key,#description,super::#name) #effect #approval #test
            }
            pub fn select_step(builder:#sdk::ProjectBuilder)->#sdk::Result<#sdk::ProjectBuilder> {
                Ok(definition().select(builder,source()))
            }
        }
    } else {
        Tokens::new()
    };
    let constructor = if count == 2 {
        quote!(scoped)
    } else {
        quote!(new)
    };
    let registration = match kind {
        Kind::Tool => quote! {
            pub fn attachment()->#sdk::authoring::AgentTool {
                #sdk::authoring::AgentTool::new(module_path!(),source(),register())
            }
            pub fn tool() -> (::std::string::String, ::std::sync::Arc<dyn #sdk::Tool>) { register() }
            pub fn register() -> (::std::string::String, ::std::sync::Arc<dyn #sdk::Tool>) {
                definition().registration()
            }
            pub fn definition() -> #sdk::authoring::Tool<#input, #output> {
                #sdk::authoring::Tool::#constructor(#key,#description,super::#name) #effect #approval
            }
        },
        Kind::Step => quote! {
            #typed_step
            pub fn register(options: #sdk::StepOptions) -> #sdk::Node {
                #sdk::function_authoring::function_step::<#input, #output>(metadata(), #handler, options)
            }
        },
        Kind::Workflow => quote! {
            #typed_step
            pub fn register(options: #sdk::WorkflowOptions) -> #sdk::Result<(::std::string::String, #sdk::Graph)> {
                #sdk::function_authoring::function_workflow::<#input, #output>(metadata(), #handler, options)
            }
        },
        Kind::Agent => quote! {
            pub fn register(options: #sdk::AgentOptions) -> #sdk::AgentRegistration<'static> {
                #sdk::function_authoring::function_agent::<#input, #output>(metadata(), options, #handler)
            }
        },
    };
    Ok(quote! {
        #function
        #visibility mod #name {
            #[allow(unused_imports)]
            use super::*;
            #owner
            pub fn metadata() -> #sdk::ComponentMetadata {
                #sdk::function_authoring::component_metadata::<#input, #output>(#key, #description)
            }
            #declaration
            #registration
        }
    })
}

fn result_type(output: &ReturnType) -> syn::Result<&Type> {
    if let ReturnType::Type(_, ty) = output
        && let Type::Path(path) = ty.as_ref()
        && let Some(segment) = path.path.segments.last()
        && segment.ident == "Result"
        && let PathArguments::AngleBracketed(arguments) = &segment.arguments
        && let Some(GenericArgument::Type(success)) = arguments.args.first()
    {
        if matches!(success, Type::Reference(_)) {
            return Err(syn::Error::new(
                success.span(),
                "successful output must be owned",
            ));
        }
        return Ok(success);
    }
    Err(syn::Error::new(
        output.span(),
        "component handler must return Result<Output>; schemas use its successful output type",
    ))
}

/// Compatibility spelling; implementation lives alongside the attribute macros.
#[proc_macro]
pub fn typed_tool(input: TokenStream) -> TokenStream {
    let args = parse_macro_input!(input with Punctuated::<Expr, Token![,]>::parse_terminated);
    if args.len() != 3 {
        return syn::Error::new_spanned(args, "typed_tool! expects name, description and handler")
            .into_compile_error()
            .into();
    }
    let key = &args[0];
    let description = &args[1];
    let handler = &args[2];
    quote!(::agent360_sdk::inferred_tool(#key, #description, #handler)).into()
}
struct LegacyAgent {
    key: Expr,
    instructions: Expr,
    model: Expr,
    provider: Expr,
    tools: Expr,
    description: Option<Expr>,
    policy: Option<Expr>,
}
impl Parse for LegacyAgent {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let key = input.parse()?;
        input.parse::<Token![,]>()?;
        let instructions = input.parse()?;
        input.parse::<Token![,]>()?;
        let model = input.parse()?;
        input.parse::<Token![,]>()?;
        let provider = input.parse()?;
        input.parse::<Token![,]>()?;
        let tools = input.parse()?;
        let mut description = None;
        let mut policy = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let option: syn::Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let target = match option.to_string().as_str() {
                "description" => &mut description,
                "policy" => &mut policy,
                _ => {
                    return Err(syn::Error::new(
                        option.span(),
                        "expected description or policy",
                    ));
                }
            };
            if target.is_some() {
                return Err(syn::Error::new(option.span(), "duplicate agent option"));
            }
            *target = Some(input.parse()?);
        }
        Ok(Self {
            key,
            instructions,
            model,
            provider,
            tools,
            description,
            policy,
        })
    }
}
#[proc_macro]
pub fn agent_registration(input: TokenStream) -> TokenStream {
    let LegacyAgent {
        key,
        instructions,
        model,
        provider,
        tools,
        description,
        policy,
    } = parse_macro_input!(input as LegacyAgent);
    let Expr::Array(array) = tools else {
        return syn::Error::new_spanned(
            tools,
            "agent_registration! tools must be an explicit array",
        )
        .into_compile_error()
        .into();
    };
    let tools = array.elems;
    let description = description.map(|d| quote!(let agent = agent.with_description(#d);));
    let policy = policy.map(|p| quote!(let agent = agent.with_policy(#p);));
    quote!({
        let key: ::std::string::String = (#key).into();
        let agent = ::agent360_sdk::Agent::new(key.clone(), #instructions, #model);
        #description
        #policy
        ::agent360_sdk::AgentRegistration::owned(key, agent, #provider, ::std::vec![#tools])
    })
    .into()
}

/// Attach the exact source compiled by Cargo, relative to src/agent360_src.
#[proc_macro]
pub fn project_source(input: TokenStream) -> TokenStream {
    let file = parse_macro_input!(input as syn::LitStr);
    let path = format!("src/agent360_src/{}", file.value());
    if !file
        .value()
        .split('/')
        .all(|p| !p.is_empty() && p != "." && p != ".." && !p.contains('\\'))
    {
        return syn::Error::new(file.span(), "expected a relative component path")
            .into_compile_error()
            .into();
    }
    quote! {
        ::agent360_sdk::ProjectSource::new(#path, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", #path)))
    }.into()
}

// Project declarations call the same typed builder methods as explicit Rust.
// No scanning, plugin loading or defaults beyond the project source itself.
struct Declarations {
    start: Expr,
    source: Option<Expr>,
    entries: Vec<(syn::Ident, Punctuated<Expr, Token![,]>, Option<syn::LitStr>)>,
}
impl Parse for Declarations {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let start = input.parse()?;
        let source = if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        input.parse::<Token![;]>()?;
        let mut entries = Vec::new();
        while !input.is_empty() {
            let method: syn::Ident = input.parse()?;
            let args;
            syn::parenthesized!(args in input);
            if method == "triggered_workflow" {
                let trigger = args.call(syn::Path::parse_mod_style)?;
                args.parse::<Token![=>]>()?;
                let workflow = args.call(syn::Path::parse_mod_style)?;
                if !args.is_empty() {
                    return Err(args.error("expected one trigger => workflow pair"));
                }
                input.parse::<Token![;]>()?;
                let mut params = Punctuated::new();
                params.push(syn::parse_quote!(#trigger::TRIGGER_ID));
                params.push(syn::parse_quote!(#workflow::WORKFLOW_ID));
                let loc = quote::quote_spanned!(method.span()=>line!());
                let args = syn::parse_quote!(#trigger::TRIGGER_ID,#loc,stringify!(#trigger),stringify!(#workflow));
                entries.push((quote::format_ident!("pair_source"), args, None));
                entries.push((method, params, None));
                continue;
            }
            let params = args.parse_terminated(Expr::parse, Token![,])?;
            if method == "trigger"
                && (params.len() != 1
                    || !matches!(params.first(), Some(Expr::Path(_)))
                    || input.peek(Token![@]))
            {
                return Err(syn::Error::new(
                    method.span(),
                    "select a named trigger, use triggered_workflow(trigger => workflow) for a pair",
                ));
            }
            let path = if input.peek(Token![@]) {
                input.parse::<Token![@]>()?;
                if input.peek(syn::LitStr) {
                    Some(input.parse()?)
                } else {
                    let module = syn::Path::parse_mod_style(input)?;
                    let path = module
                        .segments
                        .iter()
                        .map(|s| s.ident.to_string())
                        .collect::<Vec<_>>()
                        .join("/");
                    Some(syn::LitStr::new(&format!("{path}.rs"), module.span()))
                }
            } else {
                None
            };
            input.parse::<Token![;]>()?;
            entries.push((method, params, path));
        }
        Ok(Self {
            start,
            source,
            entries,
        })
    }
}
fn declarations(d: Declarations, project: bool) -> Tokens {
    let start = d.start;
    let builder = if project {
        let source = d
            .source
            .map(|s| quote!(#s))
            .unwrap_or_else(|| quote!(::agent360_sdk::project_source!("project.rs")));
        quote!(::agent360_sdk::Project::builder(#start,#source))
    } else {
        if let Some(s) = d.source {
            return syn::Error::new(s.span(), "register! takes an existing builder")
                .into_compile_error();
        }
        quote!((#start))
    };
    let calls = d.entries.into_iter().map(|(method, mut args, path)| {
        if args.len() == 1 {
            if method == "identity" && path.is_none() {
                return quote!(.project_identity(#args)?);
            }
            if method == "workspace" && matches!(args.first(), Some(Expr::Struct(_))) {
                return match path {
                    Some(owner) => quote!(.inline_workspace_from(#args, ::agent360_sdk::project_source!(#owner))?),
                    None => quote!(.inline_workspace(#args)?),
                };
            }
        }
        if path.is_none()
            && args.len() == 1
            && let Expr::Path(name) = &args[0]
        {
            match method.to_string().as_str() {
                "workflow" if name.path.get_ident().is_some()=>return quote!(.workflow_source(#name::WORKFLOW_ID,stringify!(#name)).select_named(#name::select_workflow)?),
                "memory" | "data_table" | "sandbox" | "workspace" | "connected_app"
                | "mcp_server" | "skill" | "storage" | "workflow" | "step" | "agent"
                | "channel" | "processor" | "trigger" | "notification" | "model_profile"
                | "observability" => {
                    let select = quote::format_ident!("select_{}", method);
                    return quote!(.select_named(#name::#select)?);
                }
                "tool" => return quote!(.tool(#name::register(),#name::source())),
                _ => {}
            }
        }
        if let Some(p) = path {
            args.push(syn::parse_quote!(::agent360_sdk::project_source!(#p)))
        }
        quote!(.#method(#args))
    });
    quote!(#builder #(#calls)*)
}
/// Begin an explicit project declaration. The result is a normal ProjectBuilder.
#[proc_macro]
pub fn project(input: TokenStream) -> TokenStream {
    declarations(parse_macro_input!(input as Declarations), true).into()
}
/// Add selected registrations to a builder without starting a new project.
#[proc_macro]
pub fn register(input: TokenStream) -> TokenStream {
    declarations(parse_macro_input!(input as Declarations), false).into()
}
/// Embed the current package's startup evidence, never a live host checkout.
#[proc_macro]
pub fn build_inputs(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as syn::parse::Nothing);
    embedded_inputs().into()
}

fn embedded_inputs() -> Tokens {
    quote! {::agent360_sdk::launch::BuildInputs::embedded(
        env!("CARGO_MANIFEST_DIR"),
        include_str!(concat!(env!("OUT_DIR"), "/digests.json")),
        env!("AGENT360_GIT_EVIDENCE")
    )}
}

fn compiled() -> Tokens {
    let evidence = embedded_inputs();
    quote! {::agent360_sdk::launch::CompiledProject::new(#evidence,agent360_src::project::project)}
}

/// For applications embedding the project inside an existing host.
#[proc_macro]
pub fn compiled_project(input: TokenStream) -> TokenStream {
    parse_macro_input!(input as syn::parse::Nothing);
    let entry = compiled();
    quote! {{
        mod agent360_src { include!(concat!(env!("OUT_DIR"),"/agent360_modules.rs")); }
        #entry
    }}
    .into()
}

/// Generate the default Agent360 executable, including explicitly imported modules.
#[proc_macro]
pub fn launch(input: TokenStream) -> TokenStream {
    if !input.is_empty() {
        let host = parse_macro_input!(input as syn::Ident);
        return quote!{
          mod #host;
          mod agent360_src {include!(concat!(env!("OUT_DIR"),"/agent360_modules.rs"));}
          fn main()->::agent360_sdk::Result<()>{#host::deployment().run(::agent360_sdk::build_inputs!())}
        }.into();
    }
    parse_macro_input!(input as syn::parse::Nothing);
    let evidence = embedded_inputs();
    quote! {
        mod agent360_src { include!(concat!(env!("OUT_DIR"),"/agent360_modules.rs")); }
        fn main()->::agent360_sdk::Result<()>{ ::agent360_sdk::launch::start(#evidence,agent360_src::project::project) }
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn expansion(kind: Kind, source: &str, options: &str) -> syn::Result<Tokens> {
        expand(
            kind,
            Punctuated::parse_terminated.parse_str(options)?,
            syn::parse_str(source)?,
        )
    }
    use syn::parse::Parser;
    #[test]
    fn standalone_triggers_cannot_route_workflows() {
        for bad in [
            "trigger(a => b);",
            "trigger(a,b);",
            "trigger(a) @ a;",
            "triggered_workflow(a,b);",
            "triggered_workflow(a => b => c);",
        ] {
            assert!(syn::parse_str::<Declarations>(&format!("app; {bad}")).is_err());
        }
        assert!(syn::parse_str::<Declarations>("app; trigger(builtins::CRON); trigger(day); workflow(plan); triggered_workflow(day => plan);").is_ok());
    }
    #[test]
    fn errors_explain_unsupported_signatures_and_options() {
        for (source, expected) in [
            (
                "async fn bad(x: u32) -> Result<u32> { Ok(x) }",
                "synchronous",
            ),
            ("fn bad<T>(x: T) -> Result<T> { Ok(x) }", "nongeneric"),
            (
                "fn bad(x: &str) -> Result<String> { Ok(x.into()) }",
                "owned typed",
            ),
            ("fn bad(x: u32) -> u32 { x }", "Result<Output>"),
            (
                "fn bad(x: u32) -> Result<&str> { todo!() }",
                "output must be owned",
            ),
        ] {
            assert!(
                expansion(Kind::Tool, source, "")
                    .unwrap_err()
                    .to_string()
                    .contains(expected)
            );
        }
        for (options, expected) in [
            ("unknown = true", "unknown authoring"),
            ("name = \"x\", name = \"y\"", "duplicate"),
            ("name = \" \"", "blank"),
            ("sdk = 1", "sdk must be a path"),
        ] {
            assert!(
                expansion(
                    Kind::Step,
                    "fn good(x: u32) -> Result<u32> { Ok(x) }",
                    options
                )
                .unwrap_err()
                .to_string()
                .contains(expected)
            );
        }
        assert!(expansion(Kind::Agent, "fn bad(x: u32) -> Result<u32> { Ok(x) }", "").is_err());
    }
}
