//! Lightweight stdlib-only Julia `Main` variable snapshot query and parser.
//!
//! Queries user-defined bindings in `Main` without requiring `Arrow.jl` or any
//! external Julia package, and without copying full array or table buffers.

use scires_core::{DType, Language, Value, Variable};
use scires_kernel::{KernelError, Output};
use serde::Deserialize;

/// Prefix written before the JSON snapshot line on stdout.
pub(crate) const SNAPSHOT_PREFIX: &str = "SCIRES_VARS:";

/// Self-contained, stdlib-only Julia expression that inspects `Main` inside a
/// local `let` block (leaving zero helper bindings in `Main`) and prints a
/// single `SCIRES_VARS:<json>` line to stdout.
pub(crate) const JULIA_VARIABLES_SNIPPET: &str = r##"
let
    _esc(s::AbstractString) = begin
        io = IOBuffer()
        write(io, '"')
        for c in s
            if c == '"'
                write(io, "\\\"")
            elseif c == '\\'
                write(io, "\\\\")
            elseif c == '\n'
                write(io, "\\n")
            elseif c == '\r'
                write(io, "\\r")
            elseif c == '\t'
                write(io, "\\t")
            elseif UInt32(c) < 0x20
                write(io, "\\u", lpad(string(UInt32(c), base=16), 4, '0'))
            else
                write(io, c)
            end
        end
        write(io, '"')
        String(take!(io))
    end

    _trunc(s::AbstractString, limit::Int=120) =
        length(s) <= limit ? String(s) : string(first(s, limit), "…")

    _dtype_tag(::Type{T}) where {T} = begin
        U = Base.nonmissingtype(T)
        U === Bool && return "bool"
        U === Int8 && return "i8"
        U === Int16 && return "i16"
        U === Int32 && return "i32"
        U === Int64 && return "i64"
        U === Int128 && return "i128"
        U === UInt8 && return "u8"
        U === UInt16 && return "u16"
        U === UInt32 && return "u32"
        U === UInt64 && return "u64"
        U === UInt128 && return "u128"
        U === Float16 && return "f16"
        U === Float32 && return "f32"
        U === Float64 && return "f64"
        U === ComplexF16 && return "c16"
        U === ComplexF32 && return "c32"
        U === ComplexF64 && return "c64"
        U <: AbstractString && return "str"
        return "object"
    end

    _float_json(x::Real) = begin
        f = Float64(x)
        if isnan(f)
            return "\"NaN\""
        elseif isinf(f)
            return f > 0 ? "\"Inf\"" : "\"-Inf\""
        else
            return string(f)
        end
    end

    _is_col_table(val) = begin
        val isa NamedTuple || return false
        isempty(val) && return false
        len = nothing
        for c in values(val)
            c isa AbstractVector || return false
            if len === nothing
                len = length(c)
            elseif length(c) != len
                return false
            end
        end
        return true
    end

    _encode_val(val) = begin
        if val === nothing || val === missing
            return "{\"kind\":\"nil\"}"
        elseif val isa Bool
            return string("{\"kind\":\"bool\",\"value\":", val ? "true" : "false", "}")
        elseif val isa Signed
            if typemin(Int64) <= val <= typemax(Int64)
                return string("{\"kind\":\"int\",\"value\":", Int64(val), "}")
            else
                return string(
                    "{\"kind\":\"opaque\",\"type_name\":", _esc(string(typeof(val))),
                    ",\"summary\":", _esc(_trunc(string(val))), "}"
                )
            end
        elseif val isa Unsigned
            if val <= UInt64(typemax(Int64))
                return string("{\"kind\":\"int\",\"value\":", Int64(val), "}")
            else
                return string(
                    "{\"kind\":\"opaque\",\"type_name\":", _esc(string(typeof(val))),
                    ",\"summary\":", _esc(_trunc(string(val))), "}"
                )
            end
        elseif val isa AbstractFloat
            return string("{\"kind\":\"float\",\"value\":", _float_json(val), "}")
        elseif val isa Complex{<:Real}
            return string(
                "{\"kind\":\"complex\",\"re\":", _float_json(real(val)),
                ",\"im\":", _float_json(imag(val)), "}"
            )
        elseif val isa AbstractString
            return string("{\"kind\":\"str\",\"value\":", _esc(_trunc(val)), "}")
        elseif nameof(typeof(val)) === :SparseMatrixCSC
            nrows, ncols = size(val)
            nnz_count = length(getfield(val, :nzval))
            summary = string(nrows, "×", ncols, " sparse (", nnz_count, " nnz)")
            return string(
                "{\"kind\":\"opaque\",\"type_name\":", _esc(string(typeof(val))),
                ",\"summary\":", _esc(summary), "}"
            )
        elseif val isa AbstractArray
            shape_json = string("[", join(size(val), ","), "]")
            dt = _dtype_tag(eltype(val))
            prev = String[]
            for x in Iterators.take(val, 8)
                push!(prev, _esc(_trunc(repr(x), 32)))
            end
            return string(
                "{\"kind\":\"array\",\"shape\":", shape_json,
                ",\"dtype\":", _esc(dt),
                ",\"preview\":[", join(prev, ","), "]}"
            )
        elseif _is_col_table(val)
            nrows = length(first(values(val)))
            cols = String[]
            for (k, c) in pairs(val)
                push!(cols, string("[", _esc(string(k)), ",", _esc(_dtype_tag(eltype(c))), "]"))
            end
            return string(
                "{\"kind\":\"table\",\"rows\":", nrows,
                ",\"columns\":[", join(cols, ","), "]}"
            )
        else
            summary = try
                _trunc(sprint(show, val; context=:limit => true))
            catch
                string(typeof(val))
            end
            return string(
                "{\"kind\":\"opaque\",\"type_name\":", _esc(string(typeof(val))),
                ",\"summary\":", _esc(summary), "}"
            )
        end
    end

    excluded = Set((:Base, :Core, :Main, :ans, :In, :Out, :eval, :include, :clear_history, :InteractiveUtils))
    entries = String[]
    for sym in names(Main; all=false, imported=false)
        sym in excluded && continue
        sname = string(sym)
        (startswith(sname, "#") || startswith(sname, "__SciRes")) && continue
        isdefined(Main, sym) || continue
        val = getfield(Main, sym)
        (val isa Module || val isa Function || val isa Type) && continue
        push!(entries, string("{\"name\":", _esc(sname), ",\"value\":", _encode_val(val), "}"))
    end
    println("SCIRES_VARS:[", join(entries, ","), "]")
end
"##;

const EXCLUDED_NAMES: &[&str] = &[
    "Base",
    "Core",
    "Main",
    "ans",
    "In",
    "Out",
    "eval",
    "include",
    "clear_history",
    "InteractiveUtils",
];

#[derive(Debug, Deserialize)]
struct RawEntry {
    name: String,
    value: RawValue,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum FloatOrSpecial {
    Number(f64),
    Special(String),
}

impl FloatOrSpecial {
    fn into_f64(self) -> Result<f64, KernelError> {
        match self {
            Self::Number(v) => Ok(v),
            Self::Special(s) => match s.as_str() {
                "NaN" => Ok(f64::NAN),
                "Inf" => Ok(f64::INFINITY),
                "-Inf" => Ok(f64::NEG_INFINITY),
                other => Err(KernelError::Protocol(format!(
                    "unexpected special float token `{other}` in variable snapshot"
                ))),
            },
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum RawValue {
    Nil,
    Bool {
        value: bool,
    },
    Int {
        value: i64,
    },
    Float {
        value: FloatOrSpecial,
    },
    Complex {
        re: FloatOrSpecial,
        im: FloatOrSpecial,
    },
    Str {
        value: String,
    },
    Array {
        shape: Vec<usize>,
        dtype: String,
        preview: Vec<String>,
    },
    Table {
        rows: usize,
        columns: Vec<(String, String)>,
    },
    Opaque {
        type_name: String,
        summary: String,
    },
}

fn parse_dtype(tag: &str) -> DType {
    match tag {
        "bool" => DType::Bool,
        "i8" => DType::Int(8),
        "i16" => DType::Int(16),
        "i32" => DType::Int(32),
        "i64" => DType::Int(64),
        "i128" => DType::Int(128),
        "u8" => DType::UInt(8),
        "u16" => DType::UInt(16),
        "u32" => DType::UInt(32),
        "u64" => DType::UInt(64),
        "u128" => DType::UInt(128),
        "f16" => DType::Float(16),
        "f32" => DType::Float(32),
        "f64" => DType::Float(64),
        "c16" => DType::Complex(16),
        "c32" => DType::Complex(32),
        "c64" => DType::Complex(64),
        "str" => DType::Str,
        _ => DType::Object,
    }
}

fn is_internal_name(name: &str) -> bool {
    name.starts_with('#')
        || name.starts_with("__SciRes")
        || EXCLUDED_NAMES.contains(&name)
}

/// Extract the `SCIRES_VARS:<json>` payload from silent execution outputs.
///
/// Concatenates all [`Output::Stdout`] chunks before scanning lines because
/// IJulia may split long stdout lines across multiple `stream` IOPub messages.
pub(crate) fn extract_snapshot_json(outputs: &[Output]) -> Result<String, KernelError> {
    let mut combined = String::new();
    for output in outputs {
        if let Output::Stdout(text) = output {
            combined.push_str(text);
        }
    }
    combined
        .lines()
        .find_map(|line| line.trim().strip_prefix(SNAPSHOT_PREFIX).map(ToOwned::to_owned))
        .ok_or_else(|| {
            KernelError::Protocol("Julia variable snapshot did not emit SCIRES_VARS output".into())
        })
}

/// Parse a JSON variable snapshot array into sorted [`Variable`] summaries,
/// filtering out any internal or reserved bindings.
pub(crate) fn parse_variables_snapshot(json_str: &str) -> Result<Vec<Variable>, KernelError> {
    let entries: Vec<RawEntry> = serde_json::from_str(json_str).map_err(|error| {
        KernelError::Protocol(format!("invalid Julia variable snapshot JSON: {error}"))
    })?;

    let mut vars = Vec::with_capacity(entries.len());
    for entry in entries {
        if is_internal_name(&entry.name) {
            continue;
        }
        let value = match entry.value {
            RawValue::Nil => Value::Nil,
            RawValue::Bool { value } => Value::Bool(value),
            RawValue::Int { value } => Value::Int(value),
            RawValue::Float { value } => Value::Float(value.into_f64()?),
            RawValue::Complex { re, im } => Value::Complex {
                re: re.into_f64()?,
                im: im.into_f64()?,
            },
            RawValue::Str { value } => Value::Str(value),
            RawValue::Array {
                shape,
                dtype,
                preview,
            } => Value::Array {
                shape,
                dtype: parse_dtype(&dtype),
                preview,
            },
            RawValue::Table { rows, columns } => Value::Table {
                columns: columns
                    .into_iter()
                    .map(|(name, dt)| (name, parse_dtype(&dt)))
                    .collect(),
                rows,
            },
            RawValue::Opaque { type_name, summary } => Value::Opaque { type_name, summary },
        };
        vars.push(Variable::new(entry.name, Language::Julia, value));
    }

    vars.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scalars_arrays_tables_sparse_and_opaque_summaries() {
        let payload = r#"[
            {"name":"z_nil","value":{"kind":"nil"}},
            {"name":"b","value":{"kind":"bool","value":true}},
            {"name":"n","value":{"kind":"int","value":42}},
            {"name":"f_nan","value":{"kind":"float","value":"NaN"}},
            {"name":"f_inf","value":{"kind":"float","value":"-Inf"}},
            {"name":"c","value":{"kind":"complex","re":1.5,"im":-2.25}},
            {"name":"s","value":{"kind":"str","value":"hello"}},
            {"name":"mat","value":{"kind":"array","shape":[2,3],"dtype":"i32","preview":["1","2","3"]}},
            {"name":"tbl","value":{"kind":"table","rows":3,"columns":[["id","i64"],["val","f64"]]}},
            {"name":"sp","value":{"kind":"opaque","type_name":"SparseMatrixCSC{Float64, Int64}","summary":"3×2 sparse (3 nnz)"}},
            {"name":"obj","value":{"kind":"opaque","type_name":"MyStruct","summary":"MyStruct(1)"}}
        ]"#;

        let vars = parse_variables_snapshot(payload).expect("snapshot parses");
        assert_eq!(vars.len(), 11);
        assert!(vars.iter().all(|v| v.language == Language::Julia));

        let by_name = |name: &str| -> &Value {
            &vars
                .iter()
                .find(|v| v.name == name)
                .unwrap_or_else(|| panic!("missing variable `{name}`"))
                .value
        };

        assert_eq!(by_name("z_nil"), &Value::Nil);
        assert_eq!(by_name("b"), &Value::Bool(true));
        assert_eq!(by_name("n"), &Value::Int(42));
        assert!(matches!(by_name("f_nan"), Value::Float(v) if v.is_nan()));
        assert_eq!(by_name("f_inf"), &Value::Float(f64::NEG_INFINITY));
        assert_eq!(by_name("c"), &Value::Complex { re: 1.5, im: -2.25 });
        assert_eq!(by_name("s"), &Value::Str("hello".into()));
        assert_eq!(
            by_name("mat"),
            &Value::Array {
                shape: vec![2, 3],
                dtype: DType::Int(32),
                preview: vec!["1".into(), "2".into(), "3".into()],
            }
        );
        assert_eq!(
            by_name("tbl"),
            &Value::Table {
                columns: vec![
                    ("id".into(), DType::Int(64)),
                    ("val".into(), DType::Float(64)),
                ],
                rows: 3,
            }
        );
        assert_eq!(
            by_name("sp"),
            &Value::Opaque {
                type_name: "SparseMatrixCSC{Float64, Int64}".into(),
                summary: "3×2 sparse (3 nnz)".into(),
            }
        );
        assert_eq!(
            by_name("obj"),
            &Value::Opaque {
                type_name: "MyStruct".into(),
                summary: "MyStruct(1)".into(),
            }
        );
    }

    #[test]
    fn filters_internal_and_reserved_names_and_sorts_deterministically() {
        let payload = r##"[
            {"name":"__SciResDataPlane","value":{"kind":"opaque","type_name":"Module","summary":"x"}},
            {"name":"__SciResHelper","value":{"kind":"int","value":1}},
            {"name":"Base","value":{"kind":"opaque","type_name":"Module","summary":"Base"}},
            {"name":"Core","value":{"kind":"opaque","type_name":"Module","summary":"Core"}},
            {"name":"Main","value":{"kind":"opaque","type_name":"Module","summary":"Main"}},
            {"name":"ans","value":{"kind":"int","value":99}},
            {"name":"In","value":{"kind":"opaque","type_name":"Dict","summary":"{}"}},
            {"name":"Out","value":{"kind":"opaque","type_name":"Dict","summary":"{}"}},
            {"name":"#1#2","value":{"kind":"int","value":0}},
            {"name":"zeta","value":{"kind":"int","value":2}},
            {"name":"alpha","value":{"kind":"int","value":1}}
        ]"##;

        let vars = parse_variables_snapshot(payload).expect("snapshot parses");
        let names: Vec<&str> = vars.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "zeta"]);
    }

    #[test]
    fn extracts_snapshot_line_across_multiple_stdout_chunks_and_rejects_malformed_json() {
        let outputs = vec![
            Output::Stdout("unrelated\n".into()),
            Output::Stdout("SCIRES_VARS:[{\"name\":\"x\",".into()),
            Output::Stdout("\"value\":{\"kind\":\"int\",\"value\":7}}]\n".into()),
        ];
        let json = extract_snapshot_json(&outputs).expect("prefix found across chunks");
        let vars = parse_variables_snapshot(&json).expect("valid JSON");
        assert_eq!(vars, vec![Variable::new("x", Language::Julia, Value::Int(7))]);

        assert!(matches!(
            extract_snapshot_json(&[Output::Stdout("no prefix".into())]),
            Err(KernelError::Protocol(_))
        ));
        assert!(matches!(
            parse_variables_snapshot("not-json"),
            Err(KernelError::Protocol(_))
        ));
    }
}
