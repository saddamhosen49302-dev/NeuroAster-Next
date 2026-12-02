//! Builtin function metadata for autocomplete, hover docs, and signature help.

pub struct BuiltinSpec {
    pub name: &'static str,
    pub alias_of: Option<&'static str>,
    pub signature: &'static str,
    pub doc: &'static str,
}

pub const JSON_BUILTINS: &[BuiltinSpec] = &[
    BuiltinSpec {
        name: "json_get_str",
        alias_of: None,
        signature: "fn json_get_str(json: string, key: string) -> string",
        doc: "Extracts a string (or raw scalar) value for `key` from a JSON object string. Returns `\"\"` if missing.",
    },
    BuiltinSpec {
        name: "জেসন_নাও_স্ট্রিং",
        alias_of: Some("json_get_str"),
        signature: "fn জেসন_নাও_স্ট্রিং(json: string, key: string) -> string",
        doc: "JSON অবজেক্ট স্ট্রিং থেকে `key`-এর স্ট্রিং মান বের করে। না থাকলে খালি স্ট্রিং (`\"\"`) দেয়। (Alias of `json_get_str`)",
    },
    BuiltinSpec {
        name: "json_get_int",
        alias_of: None,
        signature: "fn json_get_int(json: string, key: string) -> int",
        doc: "Extracts an integer (or boolean `1`/`0`) value for `key` from a JSON object string. Returns `0` if missing.",
    },
    BuiltinSpec {
        name: "জেসন_নাও_সংখ্যা",
        alias_of: Some("json_get_int"),
        signature: "fn জেসন_নাও_সংখ্যা(json: string, key: string) -> int",
        doc: "JSON অবজেক্ট স্ট্রিং থেকে `key`-এর পূর্ণসংখ্যা মান বের করে। না থাকলে `0` দেয়। (Alias of `json_get_int`)",
    },
    BuiltinSpec {
        name: "json_array_len",
        alias_of: None,
        signature: "fn json_array_len(json: string) -> int",
        doc: "Returns the number of top-level elements in a JSON array string.",
    },
    BuiltinSpec {
        name: "জেসন_তালিকা_দৈর্ঘ্য",
        alias_of: Some("json_array_len"),
        signature: "fn জেসন_তালিকা_দৈর্ঘ্য(json: string) -> int",
        doc: "JSON অ্যারে স্ট্রিং-এ মোট কয়টি উপাদান আছে তা গণনা করে। (Alias of `json_array_len`)",
    },
    BuiltinSpec {
        name: "json_array_get",
        alias_of: None,
        signature: "fn json_array_get(json: string, index: int) -> string",
        doc: "Returns the raw JSON element slice at `index` from a JSON array string, or `\"\"` if out of bounds.",
    },
    BuiltinSpec {
        name: "জেসন_তালিকা_নাও",
        alias_of: Some("json_array_get"),
        signature: "fn জেসন_তালিকা_নাও(json: string, index: int) -> string",
        doc: "JSON অ্যারে স্ট্রিং-এর `index` তম উপাদানটি স্ট্রিং হিসেবে ফেরত দেয়। (Alias of `json_array_get`)",
    },
    BuiltinSpec {
        name: "json_obj_str",
        alias_of: None,
        signature: "fn json_obj_str(key: string, val: string) -> string",
        doc: "Builds a single-key JSON object string `{\"key\":\"val\"}` with proper JSON string escaping.",
    },
    BuiltinSpec {
        name: "জেসন_গড়ো_স্ট্রিং",
        alias_of: Some("json_obj_str"),
        signature: "fn জেসন_গড়ো_স্ট্রিং(key: string, val: string) -> string",
        doc: "একটি কী ও স্ট্রিং মান দিয়ে `{\"key\":\"val\"}` ফরম্যাটের JSON অবজেক্ট তৈরি করে। (Alias of `json_obj_str`)",
    },
    BuiltinSpec {
        name: "json_obj_int",
        alias_of: None,
        signature: "fn json_obj_int(key: string, val: int) -> string",
        doc: "Builds a single-key JSON object string `{\"key\":123}` from a key and integer value.",
    },
    BuiltinSpec {
        name: "জেসন_গড়ো_সংখ্যা",
        alias_of: Some("json_obj_int"),
        signature: "fn জেসন_গড়ো_সংখ্যা(key: string, val: int) -> string",
        doc: "একটি কী ও পূর্ণসংখ্যা মান দিয়ে `{\"key\":123}` ফরম্যাটের JSON অবজেক্ট তৈরি করে। (Alias of `json_obj_int`)",
    },
];

pub fn find_builtin(name: &str) -> Option<&'static BuiltinSpec> {
    JSON_BUILTINS.iter().find(|b| b.name == name)
}

pub fn builtin_hover_markdown(b: &BuiltinSpec) -> String {
    match b.alias_of {
        Some(canon) => format!(
            "```aster\n{}\n```\n\n{}\n\n_builtin function `{}` (alias of `{}`)_",
            b.signature, b.doc, b.name, canon
        ),
        None => format!(
            "```aster\n{}\n```\n\n{}\n\n_builtin function `{}`_",
            b.signature, b.doc, b.name
        ),
    }
}