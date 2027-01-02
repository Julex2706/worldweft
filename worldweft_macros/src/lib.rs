//! Derive macros for Worldweft marker traits.
//!
//! Provides [`Component`], [`Resource`], and [`Event`], which generate
//! implementations of the corresponding marker traits from the `worldweft`
//! crate.

use proc_macro::TokenStream;
use proc_macro_crate::{FoundCrate, crate_name};
use quote::quote;
use syn::{DeriveInput, parse_macro_input};

/// Generates an implementation of a Worldweft marker trait for the input type.
///
/// Parses the input as a [`syn::DeriveInput`] and generates an implementation
/// of the specified trait. The implementation is restricted to `'static`
/// instantiations of the type.
///
/// Resolves the `worldweft` crate path from the consuming crate's dependencies,
/// including renamed dependencies.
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

/// Implements the `Component` marker trait for the annotated type.
///
/// The generated implementation applies only to `'static`
/// instantiations of the type.
#[proc_macro_derive(Component)]
pub fn derive_component(input: TokenStream) -> TokenStream {
    derive_marker(input, "Component")
}

/// Implements the `Resource` marker trait for the annotated type.
///
/// The generated implementation applies only to `'static`
/// instantiations of the type.
#[proc_macro_derive(Resource)]
pub fn derive_resource(input: TokenStream) -> TokenStream {
    derive_marker(input, "Resource")
}

/// Implements the `Event` marker trait for the annotated type.
///
/// The generated implementation applies only to `'static`
/// instantiations of the type.
#[proc_macro_derive(Event)]
pub fn derive_event(input: TokenStream) -> TokenStream {
    derive_marker(input, "Event")
}
