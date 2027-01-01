use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, DeriveInput};

fn derive_marker(input: TokenStream, trait_name: &str) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let trait_path = syn::parse_str::<syn::Path>(trait_name).unwrap();

    quote! {
        impl #impl_generics #trait_path for #name #ty_generics #where_clause {}
    }.into()
}

#[proc_macro_derive(Component)]
pub fn derive_component(input: TokenStream) -> TokenStream {
    derive_marker(input, "worldweft::component::Component")
}

#[proc_macro_derive(Resource)]
pub fn derive_resource(input: TokenStream) -> TokenStream {
    derive_marker(input, "worldweft::resource::Resource")
}

#[proc_macro_derive(Event)]
pub fn derive_event(input: TokenStream) -> TokenStream {
    derive_marker(input, "worldweft::resource::events::Event")
}