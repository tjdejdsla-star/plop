//! PowerShell 속의 .NET 부르기: [형]::이름(…) 과 값.이름(…).
use super::{No, Read, Scan};
use regex::Regex;
use std::sync::LazyLock;

static CALL_STATIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\[([^\[\]]*(?:\[[^\[\]]*\])?)\])?\s*::\s*(\$?\w+)?").unwrap());
static CALL_METHOD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\??\.(""|\$\(\)|\$\w+|\w+)(\$\(\)|\{\})?"#).unwrap());

/// 값을 만들거나 읽기만 하는 .NET 형(정적 부르기를 지나가게 하는 것)
const CALM_TYPES: &[&str] = &[
    "math",
    "datetime",
    "datetimeoffset",
    "timespan",
    "guid",
    "string",
    "char",
    "int",
    "int32",
    "int64",
    "long",
    "double",
    "decimal",
    "bool",
    "boolean",
    "byte",
    "convert",
    "bitconverter",
    "io.path",
    "text.encoding",
    "text.stringbuilder",
    "regex",
    "text.regularexpressions.regex",
    "console",
    "stringcomparison",
    "stringcomparer",
    "enum",
    "array",
    "version",
    "uri",
    "net.webutility",
    "web.httputility",
    "linq.enumerable",
    "globalization.cultureinfo",
    "cultureinfo",
    "environment",
    "globalization.numberstyles",
    "stringsplitoptions",
    "consolecolor",
    "dayofweek",
    "hashtable",
    "pscustomobject",
    "ordered",
    "xml",
    "net.dns",
    "timezoneinfo",
    "system.io.fileattributes",
    "io.fileattributes",
    "io.searchoption",
    "environmentvariabletarget",
    "io.fileinfo",
    "io.directoryinfo",
    "security.cryptography.sha256",
    "security.cryptography.md5",
    "security.cryptography.sha1",
    "diagnostics.stopwatch",
    "random",
    "collections.arraylist",
    "runtime.interopservices.runtimeinformation",
    "security.principal.windowsidentity",
    "security.principal.windowsbuiltinrole",
    "net.securityprotocoltype",
    "io.compression.compressionlevel",
    "io.driveinfo",
];
const CALM_METHODS: &[&str] = &[
    "trim",
    "trimstart",
    "trimend",
    "replace",
    "split",
    "tostring",
    "substring",
    "tolower",
    "toupper",
    "tolowerinvariant",
    "toupperinvariant",
    "startswith",
    "endswith",
    "contains",
    "containskey",
    "containsvalue",
    "indexof",
    "lastindexof",
    "indexofany",
    "padleft",
    "padright",
    "join",
    "count",
    "length",
    "add",
    "addrange",
    "adddays",
    "addhours",
    "addminutes",
    "addseconds",
    "addmonths",
    "addyears",
    "subtract",
    "gettype",
    "equals",
    "insert",
    "remove",
    "format",
    "match",
    "matches",
    "ismatch",
    "compareto",
    "tochararray",
    "toarray",
    "tolist",
    "getenumerator",
    "movenext",
    "sort",
    "reverse",
    "append",
    "appendline",
    "appendformat",
    "tojson",
    "getbytes",
    "getstring",
    "getvalue",
    "item",
    "keys",
    "values",
    "touniversaltime",
    "tolocaltime",
    "tounixtimeseconds",
    "tounixtimemilliseconds",
    "computehash",
    "gethashcode",
    "next",
    "nextdouble",
    "clone",
    "copyto",
    "exists",
    "getfiles",
    "getdirectories",
    "enumeratefiles",
    "enumeratedirectories",
    "enumeratefilesysteminfos",
    "refresh",
    "waitforexit",
    "readtoend",
    "readline",
    "peek",
    "selectsinglenode",
    "selectnodes",
    "getattribute",
    "getelementsbytagname",
    "foreach",
    "where",
    "first",
    "last",
    "select",
    "elapsed",
    "start",
    "stop",
    "dispose",
    "close",
    "flush",
    "loadxml",
    "isinrole",
    "getresponseheader",
];

/// 모르는 .NET 부르기가 하나라도 있으면 No. 지우기, 끄기, 쓰기는 이름을 붙여 적는다.
pub fn dotnet(bare: &str, depth: u8, out: &mut Scan) -> Read<()> {
    let low = bare.to_lowercase();
    let mut mark = |name: &str| out.progs.push(super::Prog::act(name, depth));
    for c in CALL_STATIC.captures_iter(&low) {
        let start = c.get(0).map_or(0, |m| m.start());
        let ty = c.get(1).map_or("", |m| m.as_str()).trim().trim_start_matches("system.").to_string();
        let act = c.get(2).map_or("", |m| m.as_str());
        if ty.is_empty() {
            // FileSystem::C:\… 처럼 길을 적은 것만 넘긴다
            if low[..start].ends_with("filesystem") {
                continue;
            }
            return Err(No);
        }
        let file = matches!(ty.as_str(), "io.file" | "io.directory" | "file" | "directory");
        match act {
            "" => return Err(No),
            a if a.starts_with('$') => return Err(No),
            "delete" if file => mark("remove-item"),
            "exists" if file => {}
            a if file && (a.starts_with("read") || a.starts_with("get") || a.starts_with("enumerate") || a == "openread" || a == "opentext") => mark("[read]"),
            _ if file => mark("[file]"),
            "exit" | "failfast" if ty == "environment" => {}
            a if ty == "environment" && a.starts_with("set") => mark("[env]"),
            _ if CALM_TYPES.iter().any(|t| *t == ty) => {}
            a if a.starts_with("new") && (ty.starts_with("collections.") || ty.starts_with("text.")) => {}
            _ => return Err(No),
        }
    }
    for c in CALL_METHOD.captures_iter(&low) {
        let Some(m) = c.get(1) else { continue };
        let called = c.get(2).is_some();
        let start = c.get(0).map_or(0, |m| m.start());
        // 앞이 값이어야 부르기다. ./x.ps1 이나 a.txt 는 길이다
        let after_value = low[..start].ends_with(|c: char| c.is_alphanumeric() || matches!(c, ')' | ']' | '"' | '}' | '_'));
        if !after_value || !called {
            continue;
        }
        match m.as_str() {
            a if a.starts_with(['"', '$']) => return Err(No),
            "delete" | "deletesubkey" | "deletesubkeytree" | "deletevalue" => mark("remove-item"),
            "kill" | "closemainwindow" | "terminate" => mark("[kill]"),
            "uploadfile" | "uploadstring" | "uploaddata" | "uploadvalues" | "postasync" | "putasync" | "sendasync" | "patchasync" | "deleteasync" => {
                mark("[send]")
            }
            "moveto" | "save" | "writealltext" | "write" | "writeline" | "setvalue" | "createsubkey" | "create" | "createtext" | "appendtext" | "openwrite"
            | "extracttofile" => {
                if !low[..start].ends_with("[console]") {
                    mark("[file]")
                }
            }
            a if CALM_METHODS.contains(&a) => {}
            _ => return Err(No),
        }
    }
    Ok(())
}
