use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::{
    Data, DataEnum, DeriveInput, Fields, Generics, Variant, parse_macro_input, spanned::Spanned,
};

struct EnumData<'a> {
    name: &'a Ident,
    generics: &'a Generics,
    variants: Vec<VariantData>,
}

struct VariantData {
    name: Ident,
}

#[proc_macro_derive(EnumIter)]
pub fn derive_enum_iter(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let parsed = parse_macro_input!(input as DeriveInput);

    match generate(&parsed) {
        Ok(stream) => stream.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

fn generate(input: &DeriveInput) -> syn::Result<TokenStream> {
    if let Data::Enum(enum_data) = &input.data {
        return process_enum(input, enum_data);
    }

    Err(syn::Error::new(
        input.span(),
        "EnumIter can only be derived for enums",
    ))
}

fn process_enum(input: &DeriveInput, enum_data: &DataEnum) -> syn::Result<TokenStream> {
    let variants = enum_data
        .variants
        .iter()
        .map(parse_enum_variant)
        .collect::<syn::Result<Vec<VariantData>>>()?;

    expand(EnumData {
        name: &input.ident,
        generics: &input.generics,
        variants,
    })
}

fn parse_enum_variant(variant: &Variant) -> syn::Result<VariantData> {
    if !matches!(variant.fields, Fields::Unit) {
        return Err(syn::Error::new(
            variant.fields.span(),
            "EnumIter requires unit variants",
        ));
    }

    Ok(VariantData {
        name: variant.ident.clone(),
    })
}

fn expand(data: EnumData<'_>) -> syn::Result<TokenStream> {
    let runtime = match crate_name("enum_iter") {
        Ok(FoundCrate::Itself) => quote!(::enum_iter),
        Ok(FoundCrate::Name(name)) => {
            let name = Ident::new_raw(&name, Span::call_site());
            quote!(::#name)
        }
        Err(error) => return Err(syn::Error::new(data.name.span(), error)),
    };

    let name = data.name;
    let (impl_generics, type_generics, where_clause) = data.generics.split_for_impl();
    let count = data.variants.len();
    let variants = data.variants.into_iter().map(|variant| variant.name);

    Ok(quote! {
        impl #impl_generics #name #type_generics #where_clause {
            pub fn iter() -> #runtime::EnumIterator<Self, #count> {
                #runtime::EnumIterator::new([#(Self::#variants),*])
            }
        }
    })
}
