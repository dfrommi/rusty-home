use arch_lint::{FileContext, Location, Rule, Session, Violation, report};
use syn::{Attribute, Expr, Ident, ItemEnum, ItemStruct, Lit, Meta, Token, punctuated::Punctuated, visit::Visit};

fn main() -> anyhow::Result<()> {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=arch-lint.toml");

    // Run our project rules, not arch-lint's built-in preset.
    let session = Session::from_config_path(".", "arch-lint.toml")?.with_rules(vec![Box::new(SnakeCaseSerialization)]);
    let threshold = session.fail_on();
    let result = session.run()?;
    if result.has_violations_at(threshold) {
        anyhow::bail!("{}", report::render(&result, Default::default())?);
    }
    Ok(())
}

struct SnakeCaseSerialization;

impl Rule for SnakeCaseSerialization {
    fn name(&self) -> &'static str {
        "snake-case-serialization"
    }
    fn code(&self) -> &'static str {
        "RH001"
    }

    fn check(&self, ctx: &FileContext, ast: &syn::File) -> Vec<Violation> {
        let mut visitor = SerializationVisitor {
            ctx,
            violations: Vec::new(),
        };
        visitor.visit_file(ast);
        visitor.violations
    }
}

struct SerializationVisitor<'a> {
    ctx: &'a FileContext<'a>,
    violations: Vec<Violation>,
}

impl<'ast> Visit<'ast> for SerializationVisitor<'_> {
    fn visit_item_enum(&mut self, item: &'ast ItemEnum) {
        if derives_serialize(&item.attrs) {
            // Homebridge uses HAP service and characteristic names verbatim on MQTT.
            let case = if self.ctx.path.ends_with("src/frontends/homekit/hap.rs")
                && (item.ident == "HomekitService" || item.ident == "HomekitCharacteristic")
            {
                "PascalCase"
            } else {
                "snake_case"
            };
            self.check_attrs(&item.ident, &item.attrs, Some(case));
            for variant in &item.variants {
                self.check_attrs(&variant.ident, &variant.attrs, None);
                for field in &variant.fields {
                    self.check_attrs(field.ident.as_ref().unwrap_or(&variant.ident), &field.attrs, None);
                }
            }
        }
        syn::visit::visit_item_enum(self, item);
    }

    fn visit_item_struct(&mut self, item: &'ast ItemStruct) {
        if derives_serialize(&item.attrs) {
            self.check_attrs(&item.ident, &item.attrs, None);
            for field in &item.fields {
                self.check_attrs(field.ident.as_ref().unwrap_or(&item.ident), &field.attrs, None);
            }
        }
        syn::visit::visit_item_struct(self, item);
    }
}

impl SerializationVisitor<'_> {
    fn check_attrs(&mut self, ident: &Ident, attrs: &[Attribute], enum_case: Option<&str>) {
        let mut has_rename_all = false;
        for attr in attrs.iter().filter(|a| a.path().is_ident("serde")) {
            let Ok(args) = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
                continue;
            };
            for arg in args {
                let Some(key) = arg.path().get_ident() else { continue };
                let Some(value) = serialized_value(&arg) else { continue };
                let expected = match key.to_string().as_str() {
                    "rename_all" => {
                        has_rename_all = true;
                        enum_case.unwrap_or("snake_case")
                    }
                    "rename_all_fields" => "snake_case",
                    "rename" | "tag" | "content" if !is_snake_case(&value) => {
                        self.report(ident, format!("{key} = {value:?} must use snake_case"));
                        continue;
                    }
                    _ => continue,
                };
                if value != expected {
                    self.report(ident, format!("use {key} = {expected:?} instead of {value:?}"));
                }
            }
        }
        if let Some(case) = enum_case
            && !has_rename_all
        {
            self.report(ident, format!("add #[serde(rename_all = {case:?})]"));
        }
    }

    fn report(&mut self, ident: &Ident, message: String) {
        let start = ident.span().start();
        self.violations.push(Violation::new(
            SnakeCaseSerialization.code(),
            SnakeCaseSerialization.name(),
            SnakeCaseSerialization.default_severity(),
            Location::new(self.ctx.path.to_path_buf(), start.line, start.column + 1),
            format!("{ident}: {message}"),
        ));
    }
}

fn derives_serialize(attrs: &[Attribute]) -> bool {
    attrs.iter().filter(|a| a.path().is_ident("derive")).any(|attr| {
        attr.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)
            .is_ok_and(|paths| {
                paths
                    .iter()
                    .any(|p| p.segments.last().is_some_and(|s| s.ident == "Serialize"))
            })
    })
}

// Serde also accepts rename(serialize = "...", deserialize = "...").
fn serialized_value(meta: &Meta) -> Option<String> {
    match meta {
        Meta::NameValue(pair) => {
            let Expr::Lit(expr) = &pair.value else { return None };
            let Lit::Str(value) = &expr.lit else { return None };
            Some(value.value())
        }
        Meta::List(list) => list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .ok()?
            .iter()
            .find(|arg| arg.path().is_ident("serialize"))
            .and_then(serialized_value),
        Meta::Path(_) => None,
    }
}

fn is_snake_case(name: &str) -> bool {
    name.split('_')
        .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}
