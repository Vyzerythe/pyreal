//! The Windows version resource: the name and version Explorer shows in the program's properties
//! and that code signing checks. One rule for the client's build script and the packaging's check.

/// The product name every Windows build carries.
pub const PRODUCT_NAME: &str = "Pyreal";

/// The resource script for `version` (`major.minor.patch`, with any pre-release after a `-`) and
/// the licence's copyright line. Numbers only, so it needs no preprocessor or header.
pub fn resource_script(version: &str, copyright: &str) -> String {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut nums: Vec<u16> = core.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    nums.resize(4, 0);
    let numeric = nums
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let quoted = |s: &str| s.replace('"', "\"\"");
    let strings = [
        ("CompanyName", PRODUCT_NAME),
        ("FileDescription", PRODUCT_NAME),
        ("FileVersion", version),
        ("InternalName", "pyreal"),
        ("LegalCopyright", copyright),
        ("OriginalFilename", "Pyreal.exe"),
        ("ProductName", PRODUCT_NAME),
        ("ProductVersion", version),
    ]
    .iter()
    .map(|(k, v)| format!("      VALUE \"{k}\", \"{}\"\n", quoted(v)))
    .collect::<String>();
    format!(
        "1 VERSIONINFO\n\
         FILEVERSION {numeric}\n\
         PRODUCTVERSION {numeric}\n\
         FILEFLAGSMASK 0x3F\n\
         FILEFLAGS 0x0\n\
         FILEOS 0x40004\n\
         FILETYPE 0x1\n\
         FILESUBTYPE 0x0\n\
         BEGIN\n  \
           BLOCK \"StringFileInfo\"\n  \
           BEGIN\n    \
             BLOCK \"040904B0\"\n    \
             BEGIN\n\
         {strings}    \
             END\n  \
           END\n  \
           BLOCK \"VarFileInfo\"\n  \
           BEGIN\n    \
             VALUE \"Translation\", 0x409, 1200\n  \
           END\n\
         END\n"
    )
}

/// The licence's copyright line, or a plain one when it has none.
pub fn copyright_line(licence: &str) -> String {
    licence
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("Copyright"))
        .unwrap_or("MIT License")
        .to_owned()
}
