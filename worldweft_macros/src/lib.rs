use proc_macro::TokenStream;
use proc_macro_crate::{FoundCrate, crate_name};
use quote::quote;
use syn::{DeriveInput, parse_macro_input};

fn derive_marker(input: TokenStream, trait_name: &str) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    let name = &input.ident;

    let mut generics = input.generics.clone();
    generics.make_where_clause().predicates.push(
        syn::parse_quote!(Self: 'static)
    );

    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let crate_path = match crate_name("worldweft") {
        Ok(FoundCrate::Itself) => quote!(::worldweft),
        Ok(FoundCrate::Name(name)) => {
            let name = syn::Ident::new(&name.replace('-', "_"), proc_macro2::Span::call_site());
            quote!(::#name)
        }
        Err(error) => {
            return syn::Error::new(
                proc_macro2::Span::call_site(),
                format!("could not find the `worldweft` crate: {error}"),
            )
            .to_compile_error()
            .into();
        }
    };

    let trait_path = syn::parse_str::<syn::Path>(trait_name).unwrap();

    quote! {
        impl #impl_generics #crate_path::#trait_path for #name #ty_generics #where_clause {}
    }
    .into()
}

#[proc_macro_derive(Component)]
pub fn derive_component(input: TokenStream) -> TokenStream {
    derive_marker(input, "Component")
}

#[proc_macro_derive(Resource)]
pub fn derive_resource(input: TokenStream) -> TokenStream {
    derive_marker(input, "Resource")
}

#[proc_macro_derive(Event)]
pub fn derive_event(input: TokenStream) -> TokenStream {
    derive_marker(input, "Event")
}
