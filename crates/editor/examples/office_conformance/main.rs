//! office-conformance: measures how compatible the Editor's ODT and DOCX files are, without
//! Microsoft Word (openspec/changes/office-documents, spec "format-conformance").
//!
//! A development tool only: a Cargo example, so `cargo build --release` (CI, packages) never
//! builds it. Run with:
//!
//!     cargo run --release -p glove-edit --example office-conformance -- <command>
//!
//! Commands:
//!   setup               download the validators (pinned version and SHA-256) to the cache
//!   tools               show which tools are ready
//!   fetch               download the corpus (crates/editor/tests/corpus.toml) to the cache,
//!                       checking each file's SHA-256; files already there are not fetched again
//!   fixtures [<text>]   remake tests/docs/*.odt and *.docx from tests/docs/src/*.fodt with
//!                       LibreOffice and validate them (only the sources whose name has <text>)
//!   compare <a> <b>     the semantic judge: both through LibreOffice to flat ODT, normalized
//!                       and compared in text, structure and effective properties
//!   visual <a> <b>      LibreOffice's look of two documents (or PDFs), page by page
//!   run [--format odt|docx] [--own] [--corpus] [--only <text>] [--limit <n>] [--jobs <n>]
//!       [--no-original-check] [--cross]
//!                       open and save every document, judge it, write the report to
//!                       target/office-conformance/ (report.md, report.html); with --format
//!                       the Editor opens and saves that format itself (else the RTF baseline);
//!                       with --cross it saves each document in the other format (ODT ↔ DOCX),
//!                       judged by the validators and LibreOffice's look
//!   convert <in> <out>  open an ODT or DOCX and save it in the other format, as `run --cross`
//!                       does, to look at one case without a whole run
//!   validate [--original] <file>...
//!                       run the validator of each file's format: ODF 1.3 conformance or the
//!                       Open XML SDK; --original allows the extensions of the program that made
//!                       the file (ODF extended conformance), for documents not saved by Glove
//!
//! Everything goes to `~/.cache/glove/tools` (or `$XDG_CACHE_HOME/glove/tools`); nothing needs
//! sudo, and nothing here is used at run time by the Editor.

mod corpus;
mod fixtures;
mod report;
mod run;
mod semantic;
mod soffice;
mod tools;
mod visual;

fn usage() -> ! {
    eprintln!("usage: office-conformance setup | tools | fetch | fixtures [text] | compare <a> <b> | visual <a> <b> | convert <in> <out> | run [options] | validate [--original] <file>...");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { usage() };
    let code = match cmd.as_str() {
        "setup" => tools::setup(),
        "tools" => tools::show(),
        "fetch" => corpus::fetch(),
        "fixtures" => fixtures::make(args.get(1).map(String::as_str)),
        "visual" if args.len() == 3 => run::visual_command(std::path::Path::new(&args[1]), std::path::Path::new(&args[2])),
        "run" => run::run(&args[1..]),
        "convert" if args.len() == 3 => run::convert_command(std::path::Path::new(&args[1]), std::path::Path::new(&args[2])),
        "compare" if args.len() == 3 => semantic::command(std::path::Path::new(&args[1]), std::path::Path::new(&args[2])),
        "validate" if args.len() > 1 => {
            let original = args.iter().any(|a| a == "--original");
            let level = if original { tools::OdfLevel::Extended } else { tools::OdfLevel::Conformance };
            let files: Vec<&String> = args[1..].iter().filter(|a| *a != "--original").collect();
            if files.is_empty() {
                usage();
            }
            let mut bad = 0;
            for f in files {
                match tools::validate(std::path::Path::new(f), level) {
                    Ok(errors) if errors.is_empty() => println!("ok      {f}"),
                    Ok(errors) => {
                        bad += 1;
                        println!("ERRORS  {f}");
                        for e in errors {
                            println!("        {e}");
                        }
                    }
                    Err(e) => {
                        bad += 1;
                        println!("FAILED  {f}: {e}");
                    }
                }
            }
            i32::from(bad > 0)
        }
        _ => usage(),
    };
    std::process::exit(code);
}
