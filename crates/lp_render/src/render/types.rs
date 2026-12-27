//! The render context every section function takes (Node `lib/lp-render/types.ts`). Brands, versions and options stay
//! JSON (`{name, logoUrl?, logoDarkUrl?, colors, fonts:{head, body}}`, `RenderOpts`, `DocOpts`) with the same keys.

use serde_json::Value;

pub struct Ctx<'a> {
    /// RenderOpts.
    pub o: &'a Value,
    pub brand: Value,
    pub accent: String,
    pub sections: Vec<&'a Value>,
}
impl Ctx<'_> {
    /// `o.tagMode ?? "fill"`.
    pub fn mode(&self) -> &str {
        self.o["tagMode"].as_str().unwrap_or("fill")
    }
    pub fn editable(&self) -> bool {
        super::helpers::truthy(&self.o["editable"])
    }
}
