//! Read the actual starter literals. The TypeScript comment escapes backticks.
use sagat_domain::scripts::Language;

pub fn source(language: Language) -> String {
    let studio = include_str!("../../../frontend/apps/studio/src/features/scripts/languages.ts");
    let marker = format!("  {}: `", language.as_str());
    let (source, _) = studio
        .split_once(&marker)
        .and_then(|(_, rest)| rest.split_once("\n`,"))
        .expect("Studio starter literal");
    format!("{}\n", source.replace("\\`", "`"))
}
