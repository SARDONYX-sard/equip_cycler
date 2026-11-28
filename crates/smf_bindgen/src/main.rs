//! Generates `skse_menu_framework/src/sys.rs` from `SKSEMenuFramework.h`.
//!
//! ```sh
//! cargo run -p smf_bindgen -- crates/skse_menu_framework/include/SKSEMenuFramework.h crates/skse_menu_framework/src/sys.rs
//! ```
//!
//! The header is a cimgui-style C++ wrapper: every ImGui function is an
//! inline function that resolves its export with `GetProcAddress`:
//!
//! ```cpp
//! inline bool Begin(const char* name, bool* p_open = NULL, ImGuiWindowFlags flags = 0) {
//!     using func_t = bool (*)(const char*, bool*, ImGuiWindowFlags);
//!     func_t func = GetMenuFrameworkFunction<func_t>("igBegin");
//!     ...
//! ```
//!
//! From it we generate:
//! - scalar typedefs and function pointer typedefs,
//! - enum values as `i32` constants,
//! - structs: `#[repr(C)]` layouts when every field maps to a known type,
//!   otherwise opaque types (bitfields, unions, methods, nested types),
//! - one `unsafe fn` per export, named after the export (`igBegin`), that
//!   resolves and caches the symbol on first use.
//!
//! The hand-written `SKSEMenuFramework::` API (sections, windows, events) is
//! not generated; see `skse_menu_framework/src/lib.rs`.

#![allow(clippy::regex_creation_in_loops)] // one-shot generator

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use regex::Regex;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(input), Some(output)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: smf_bindgen <SKSEMenuFramework.h> <out.rs>");
        std::process::exit(2);
    };
    let src = std::fs::read_to_string(input).expect("cannot read header");
    let out = generate(&src);
    std::fs::write(output, out).expect("cannot write output");
}

/// Removes `//` and `/* */` comments (header strings contain no comment markers
/// that matter for us).
fn strip_comments(src: &str) -> String {
    let block = Regex::new(r"(?s)/\*.*?\*/").unwrap();
    let line = Regex::new(r"(?m)//.*$").unwrap();
    line.replace_all(&block.replace_all(src, ""), "").into_owned()
}

const RUST_KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
];

fn ident(name: &str) -> String {
    if RUST_KEYWORDS.contains(&name) || name == "func" {
        format!("{name}_")
    } else {
        name.to_owned()
    }
}

#[derive(Default)]
struct Known {
    /// Scalar typedefs and enum types (by-value OK).
    scalars: BTreeSet<String>,
    /// Structs with a generated layout (by-value OK).
    full_structs: BTreeSet<String>,
    /// Every struct name (pointers OK).
    structs: BTreeSet<String>,
    /// Function pointer typedefs (by-value OK).
    fn_ptrs: BTreeSet<String>,
}

impl Known {
    fn by_value(&self, name: &str) -> bool {
        self.scalars.contains(name)
            || self.full_structs.contains(name)
            || self.fn_ptrs.contains(name)
    }
}

fn base_type(name: &str) -> Option<&'static str> {
    Some(match name {
        "bool" => "bool",
        "char" => "c_char",
        "signed char" | "int8_t" => "i8",
        "unsigned char" | "uint8_t" => "u8",
        "short" | "signed short" | "int16_t" => "i16",
        "unsigned short" | "uint16_t" => "u16",
        "int" | "signed int" | "long" | "signed" | "int32_t" => "i32",
        "unsigned int" | "unsigned" | "unsigned long" | "uint32_t" => "u32",
        "long long" | "signed long long" | "int64_t" | "__int64" => "i64",
        "unsigned long long" | "uint64_t" => "u64",
        "float" => "f32",
        "double" => "f64",
        "size_t" => "usize",
        "va_list" => "VaList<'_>",
        _ => return None,
    })
}

/// Splits on commas at parenthesis depth 0.
fn split_top(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(cur.trim().to_owned());
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_owned());
    }
    parts
}

/// Rust type of C type `c` (no parameter name). `ret`: `void` maps to `()`.
fn rust_type(c: &str, known: &Known, ret: bool) -> Option<String> {
    let c = c.trim();
    // Function pointer: RET (*)(ARGS)
    if let Some(idx) = c.find("(*)") {
        let ret_ty = &c[..idx];
        let args = c[idx + 3..].trim();
        let args = args.strip_prefix('(')?.strip_suffix(')')?;
        return fn_ptr_type(ret_ty, args, known);
    }
    // Arrays decay to pointers (parameter context).
    if let Some(idx) = c.find('[') {
        let elem = &c[..idx];
        let inner = rust_type(elem, known, false)?;
        let constness = if elem.trim_start().starts_with("const") { "*const" } else { "*mut" };
        return Some(format!("{constness} {inner}"));
    }
    let spaced = c.replace(['*', '&'], " * ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let first_ptr = tokens.iter().position(|t| *t == "*").unwrap_or(tokens.len());
    let base_tokens: Vec<&str> =
        tokens[..first_ptr].iter().copied().filter(|t| *t != "const" && *t != "struct").collect();
    let base_const = tokens[..first_ptr].contains(&"const");
    let base_name = base_tokens.join(" ");
    let pointers = &tokens[first_ptr..];
    let depth = pointers.iter().filter(|t| **t == "*").count();

    let base = if let Some(b) = base_type(&base_name) {
        b.to_owned()
    } else if base_name == "void" {
        if depth == 0 {
            return ret.then(|| "()".to_owned());
        }
        "c_void".to_owned()
    } else if base_name.contains("::")
        || !(known.by_value(&base_name) || known.structs.contains(&base_name))
    {
        if depth == 0 {
            return None;
        }
        "c_void".to_owned()
    } else {
        if depth == 0 && !known.by_value(&base_name) {
            return None;
        }
        base_name.clone()
    };

    // Build pointers from the inside out.
    let mut ty = base;
    let mut pointee_const = base_const;
    let mut i = 0;
    while i < pointers.len() {
        if pointers[i] == "*" {
            ty = format!("{} {ty}", if pointee_const { "*const" } else { "*mut" });
            pointee_const = pointers.get(i + 1) == Some(&"const");
        }
        i += 1;
    }
    Some(ty)
}

fn fn_ptr_type(ret: &str, args: &str, known: &Known) -> Option<String> {
    let ret = rust_type(ret, known, true)?;
    let parts = split_top(args);
    let variadic = parts.iter().any(|a| a == "...");
    let args: Option<Vec<String>> = parts
        .iter()
        .filter(|a| a.as_str() != "void" && a.as_str() != "...")
        .map(|a| rust_type(strip_param_name(a, known).as_str(), known, false))
        .collect();
    let mut args = args?;
    if variadic {
        args.push("...".to_owned());
    }
    let ret = if ret == "()" { String::new() } else { format!(" -> {ret}") };
    Some(format!("Option<unsafe extern \"C\" fn({}){ret}>", args.join(", ")))
}

/// `const char* fmt` -> `const char*` when the last token is a name, not a type.
fn strip_param_name(p: &str, known: &Known) -> String {
    let p = p.split('=').next().unwrap_or(p).trim();
    let re = Regex::new(r"^(.*?[\s\*&])(\w+)(\[[^\]]*\])?$").unwrap();
    if let Some(m) = re.captures(p) {
        let name = &m[2];
        let ty = m[1].trim();
        let is_type_word = base_type(name).is_some()
            || known.by_value(name)
            || known.structs.contains(name)
            || matches!(
                name,
                "void" | "const" | "unsigned" | "signed" | "int" | "char" | "long" | "short"
            );
        if !is_type_word && !ty.is_empty() && ty != "const" && ty != "unsigned" && ty != "signed" {
            return format!("{ty}{}", m.get(3).map_or("", |a| a.as_str()));
        }
    }
    p.to_owned()
}

/// Parameter names of the inline wrapper `inline RET Name(params) {`.
fn param_names(decl: &str) -> Option<Vec<String>> {
    let open = decl.find('(')?;
    let mut depth = 0;
    let mut close = None;
    for (i, c) in decl[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let params = &decl[open + 1..close?];
    let name_re = Regex::new(r"(\w+)\s*(\[[^\]]*\])?$").unwrap();
    let fnptr_re = Regex::new(r"\(\s*\*\s*(\w+)\s*\)").unwrap();
    let mut names = Vec::new();
    for p in split_top(params) {
        if p == "..." || p == "void" {
            continue;
        }
        let p = p.split('=').next().unwrap_or(&p).trim().to_owned();
        let name = if let Some(m) = fnptr_re.captures(&p) {
            m[1].to_owned()
        } else {
            name_re.captures(&p)?[1].to_owned()
        };
        names.push(ident(&name));
    }
    Some(names)
}

struct Function {
    export: String,
    ret: String,
    args: Vec<(String, String)>,
}

/// Translates a C enum value expression to Rust.
fn enum_expr(e: &str) -> String {
    let e = e.trim();
    let cast = Regex::new(r"\(\s*(int|ImU32|unsigned int|ImGuiKey|ImGuiID)\s*\)").unwrap();
    let mut e = cast.replace_all(e, "").into_owned();
    e = e.replace('~', "!");
    let suffix = Regex::new(r"\b(0x[0-9A-Fa-f]+|\d+)[uUlL]+\b").unwrap();
    e = suffix.replace_all(&e, "$1").into_owned();
    let big_hex = Regex::new(r"\b0x([0-9A-Fa-f]{8})\b").unwrap();
    e = big_hex
        .replace_all(&e, |m: &regex::Captures| {
            let v = u32::from_str_radix(&m[1], 16).unwrap_or(0);
            if v > i32::MAX as u32 { format!("({:#X}u32 as i32)", v) } else { m[0].to_owned() }
        })
        .into_owned();
    e
}

/// Finds `{ ... }` starting at `open` (index of `{`); returns the body and the
/// index after `}`.
fn braced(src: &str, open: usize) -> Option<(&str, usize)> {
    let mut depth = 0;
    for (i, c) in src[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&src[open + 1..open + i], open + i + 1));
                }
            }
            _ => {}
        }
    }
    None
}

fn generate(header: &str) -> String {
    let src = strip_comments(header);
    let mut known = Known::default();
    let mut out_types = String::new();
    let mut out_consts = String::new();
    let mut out_structs = String::new();
    let mut out_fnptrs = String::new();
    let mut out_fns = String::new();
    let mut skipped: Vec<String> = Vec::new();

    let body = src.as_str();

    // --- forward-declared / named structs
    let struct_decl = Regex::new(r"\b(?:struct|class)\s+(\w+)\s*[;{]").unwrap();
    for m in struct_decl.captures_iter(body) {
        known.structs.insert(m[1].to_owned());
    }
    let typedef_struct = Regex::new(r"typedef\s+struct\s+(\w+)\s+(\w+)\s*;").unwrap();
    for m in typedef_struct.captures_iter(body) {
        known.structs.insert(m[2].to_owned());
    }
    let anon_struct_end = Regex::new(r"typedef\s+struct\s*(\w*)\s*\{").unwrap();
    for m in anon_struct_end.find_iter(body) {
        let open = body[m.start()..].find('{').unwrap() + m.start();
        if let Some((_, end)) = braced(body, open) {
            let rest = &body[end..];
            if let Some(name) = Regex::new(r"^\s*(\w+)\s*;").unwrap().captures(rest) {
                known.structs.insert(name[1].to_owned());
            }
        }
    }

    // --- scalar typedefs
    let typedef_scalar = Regex::new(r"(?m)^\s*typedef\s+((?:unsigned\s+|signed\s+|const\s+)*[\w]+(?:\s+long)?(?:\s*\*)*)\s+(\w+)\s*;").unwrap();
    let mut typedefs: Vec<(String, String)> = Vec::new();
    for m in typedef_scalar.captures_iter(body) {
        let (ty, name) = (m[1].trim().to_owned(), m[2].to_owned());
        if ty.starts_with("struct") || ty.starts_with("enum") || known.structs.contains(&name) {
            continue;
        }
        typedefs.push((ty, name));
    }
    // Resolve in order (later typedefs may reference earlier ones).
    let mut scalar_types: BTreeMap<String, String> = BTreeMap::new();
    let mut pending = typedefs;
    for _ in 0..4 {
        let mut next = Vec::new();
        for (ty, name) in pending {
            if known.scalars.contains(&name) {
                continue;
            }
            match rust_type(&ty, &known, false) {
                Some(rt) => {
                    let _ = writeln!(out_types, "pub type {name} = {rt};");
                    let resolved = scalar_types.get(&rt).cloned().unwrap_or(rt);
                    scalar_types.insert(name.clone(), resolved);
                    known.scalars.insert(name);
                }
                None => next.push((ty, name)),
            }
        }
        pending = next;
    }
    for (ty, name) in pending {
        skipped.push(format!("typedef {ty} {name}"));
    }

    // --- enums
    let enum_re = Regex::new(r"typedef\s+enum\s*\w*\s*\{").unwrap();
    let entry_re = Regex::new(r"^\s*(\w+)\s*(?:=\s*(.+?))?\s*$").unwrap();
    let mut consts: BTreeSet<String> = BTreeSet::new();
    for m in enum_re.find_iter(body) {
        let open = m.end() - 1;
        let Some((inner, end)) = braced(body, open) else { continue };
        let Some(name) =
            Regex::new(r"^\s*(\w+)\s*;").unwrap().captures(&body[end..]).map(|c| c[1].to_owned())
        else {
            continue;
        };
        if !known.scalars.contains(&name) {
            scalar_types.insert(name.clone(), "i32".into());
            let _ = writeln!(out_types, "pub type {name} = i32;");
            known.scalars.insert(name.clone());
        }
        let mut prev: Option<String> = None;
        for entry in split_top(inner) {
            let Some(c) = entry_re.captures(&entry) else { continue };
            let cname = c[1].to_owned();
            let value = match c.get(2) {
                Some(v) => enum_expr(v.as_str()),
                None => prev.as_ref().map_or("0".to_owned(), |p| format!("{p} + 1")),
            };
            if consts.insert(cname.clone()) {
                let _ = writeln!(out_consts, "pub const {cname}: i32 = {value};");
            }
            prev = Some(cname);
        }
    }

    // --- function pointer typedefs
    let fnptr_typedef =
        Regex::new(r"typedef\s+([\w\s\*]+?)\s*\(\s*\*\s*(\w+)\s*\)\s*\(([^;]*)\)\s*;").unwrap();
    let mut fnptrs = Vec::new();
    for m in fnptr_typedef.captures_iter(body) {
        known.fn_ptrs.insert(m[2].to_owned());
        fnptrs.push((m[1].to_owned(), m[2].to_owned(), m[3].to_owned()));
    }

    // --- structs with bodies
    let struct_open = Regex::new(r"(?:typedef\s+)?struct\s+(\w*)\s*\{").unwrap();
    let mut struct_bodies: Vec<(String, String)> = Vec::new();
    let mut seen_bodies: BTreeSet<String> = BTreeSet::new();
    for m in struct_open.find_iter(body) {
        let caps = struct_open.captures(&body[m.start()..m.end()]).unwrap();
        let open = m.end() - 1;
        let Some((inner, end)) = braced(body, open) else { continue };
        let mut name = caps[1].to_owned();
        if let Some(tail) = Regex::new(r"^\s*(\w+)\s*;").unwrap().captures(&body[end..]) {
            name = tail[1].to_owned();
        }
        if name.is_empty() || !seen_bodies.insert(name.clone()) {
            continue;
        }
        struct_bodies.push((name, inner.to_owned()));
    }
    // Fields are generated only when every field type is known by value;
    // iterate so that structs depending on other full structs resolve.
    let field_re = Regex::new(r"^(.+?)\s*\b(\w+)\s*(\[([^\]]+)\])?$").unwrap();
    let mut layouts: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for _ in 0..8 {
        let mut progress = false;
        for (name, inner) in &struct_bodies {
            if layouts.contains_key(name) {
                continue;
            }
            let complex = inner.contains('(')
                || inner.contains("union")
                || inner.contains("struct")
                || inner.contains("class")
                || inner.contains("public:")
                || inner.contains("private:")
                || Regex::new(r":\s*\d+\s*;").unwrap().is_match(inner);
            if complex {
                continue;
            }
            let mut fields = Vec::new();
            let mut ok = true;
            for decl in inner.split(';').map(str::trim).filter(|d| !d.is_empty()) {
                // `float x, y` -> type `float`, names x, y
                let parts = split_top(decl);
                let Some(first) = parts.first() else { continue };
                let Some(c) = field_re.captures(first) else {
                    ok = false;
                    break;
                };
                let ty = c[1].trim().to_owned();
                let mut names = vec![(c[2].to_owned(), c.get(4).map(|a| a.as_str().to_owned()))];
                for p in &parts[1..] {
                    let p = p.trim().trim_start_matches('*');
                    let arr = Regex::new(r"^(\w+)\s*(\[([^\]]+)\])?$").unwrap();
                    match arr.captures(p) {
                        Some(a) => {
                            names.push((a[1].to_owned(), a.get(3).map(|x| x.as_str().to_owned())))
                        }
                        None => ok = false,
                    }
                }
                let Some(rt) = rust_type(&ty, &known, false) else {
                    ok = false;
                    break;
                };
                for (n, arr) in names {
                    let rt = match &arr {
                        Some(len) => format!("[{rt}; ({}) as usize]", enum_expr(len)),
                        None => rt.clone(),
                    };
                    fields.push((ident(&n), rt));
                }
            }
            if ok && !fields.is_empty() {
                known.full_structs.insert(name.clone());
                layouts.insert(name.clone(), fields);
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    // Structs made only of numbers (directly or through other such structs)
    // can derive Default/PartialEq.
    let mut plain: BTreeSet<String> = BTreeSet::new();
    let numeric = |t: &str, plain: &BTreeSet<String>| {
        matches!(
            t,
            "bool"
                | "c_char"
                | "i8"
                | "u8"
                | "i16"
                | "u16"
                | "i32"
                | "u32"
                | "i64"
                | "u64"
                | "f32"
                | "f64"
                | "usize"
        ) || scalar_types.get(t).is_some_and(|r| !r.starts_with('*') && !r.starts_with('['))
            || plain.contains(t)
    };
    loop {
        let before = plain.len();
        for (name, fields) in &layouts {
            if fields.iter().all(|(_, t)| numeric(t, &plain)) {
                plain.insert(name.clone());
            }
        }
        if plain.len() == before {
            break;
        }
    }
    for name in &known.structs {
        if known.scalars.contains(name) || known.fn_ptrs.contains(name) {
            continue;
        }
        match layouts.get(name) {
            Some(fields) => {
                let simple = plain.contains(name);
                let derives = if simple {
                    "Debug, Clone, Copy, Default, PartialEq"
                } else {
                    "Debug, Clone, Copy"
                };
                let _ =
                    writeln!(out_structs, "#[repr(C)]\n#[derive({derives})]\npub struct {name} {{");
                for (n, t) in fields {
                    let _ = writeln!(out_structs, "    pub {n}: {t},");
                }
                let _ = writeln!(out_structs, "}}\n");
            }
            None => {
                let _ = writeln!(
                    out_structs,
                    "/// Opaque (layout not generated).\n#[repr(C)]\npub struct {name} {{\n    _data: [u8; 0],\n    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,\n}}\n"
                );
            }
        }
    }
    for (ret, name, args) in fnptrs {
        match fn_ptr_type(&ret, &args, &known) {
            Some(t) => {
                let _ = writeln!(out_fnptrs, "pub type {name} = {t};");
            }
            None => {
                let _ = writeln!(out_fnptrs, "pub type {name} = *const c_void;");
            }
        }
    }

    // --- functions
    let lines: Vec<&str> = header.lines().collect();
    let func_t = Regex::new(r"using\s+func_t\s*=\s*(.+?)\(\s*\*\s*\)\s*\((.*)\)\s*;").unwrap();
    let export = Regex::new(r#"GetMenuFrameworkFunction<func_t>\("(\w+)"\)"#).unwrap();
    let mut functions: BTreeMap<String, Function> = BTreeMap::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(ft) = func_t.captures(line) else { continue };
        let Some(name) =
            lines[i + 1..(i + 4).min(lines.len())].iter().find_map(|l| export.captures(l))
        else {
            continue;
        };
        let name = name[1].to_owned();
        if functions.contains_key(&name) {
            continue;
        }
        let ret = rust_type(&ft[1], &known, true);
        let arg_types: Option<Vec<String>> = split_top(&ft[2])
            .iter()
            .filter(|a| !a.is_empty() && a.as_str() != "void")
            .map(|a| rust_type(a, &known, false))
            .collect();
        let (Some(ret), Some(arg_types)) = (ret, arg_types) else {
            skipped.push(format!("fn {name}: {}", line.trim()));
            continue;
        };
        let decl = lines[..i]
            .iter()
            .rev()
            .take(4)
            .find(|l| l.trim_end().ends_with('{') && l.contains('('));
        let names = decl
            .and_then(|d| param_names(d))
            .filter(|n| {
                n.len() == arg_types.len() && n.iter().collect::<BTreeSet<_>>().len() == n.len()
            })
            .unwrap_or_else(|| (0..arg_types.len()).map(|i| format!("a{i}")).collect());
        functions.insert(
            name.clone(),
            Function { export: name, ret, args: names.into_iter().zip(arg_types).collect() },
        );
    }
    for f in functions.values() {
        let params: Vec<String> = f.args.iter().map(|(n, t)| format!("{n}: {t}")).collect();
        let types: Vec<&str> = f.args.iter().map(|(_, t)| t.as_str()).collect();
        let names: Vec<&str> = f.args.iter().map(|(n, _)| n.as_str()).collect();
        let ret = if f.ret == "()" { String::new() } else { format!(" -> {}", f.ret) };
        let _ = writeln!(
            out_fns,
            "/// `{e}`\n#[inline]\npub unsafe fn {e}({p}){ret} {{\n    static PROC: Proc = Proc::new(c\"{e}\");\n    let func: unsafe extern \"C\" fn({t}){ret} = unsafe {{ core::mem::transmute(PROC.get()) }};\n    unsafe {{ func({n}) }}\n}}\n",
            e = f.export,
            p = params.join(", "),
            t = types.join(", "),
            n = names.join(", "),
        );
    }

    let mut out = String::new();
    out.push_str("// @generated by smf_bindgen from SKSEMenuFramework.h. Do not edit.\n");
    out.push_str("#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, clippy::all, unused)]\n\n");
    out.push_str("use core::ffi::{VaList, c_char, c_void};\n\nuse crate::Proc;\n\n");
    out.push_str("// ---- typedefs\n");
    out.push_str(&out_types);
    out.push_str("\n// ---- function pointer typedefs\n");
    out.push_str(&out_fnptrs);
    out.push_str("\n// ---- enum values\n");
    out.push_str(&out_consts);
    out.push_str("\n// ---- structs\n");
    out.push_str(&out_structs);
    out.push_str("// ---- functions\n");
    out.push_str(&out_fns);
    if !skipped.is_empty() {
        out.push_str("\n// ---- skipped\n");
        for s in skipped {
            let _ = writeln!(out, "// {s}");
        }
    }
    out
}
